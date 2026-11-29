//! Host statistics broadcast to clients as `{"type":"stats",...}` messages.
//! Sampled every 2s with `sysinfo`; each connected socket forwards the latest
//! snapshot so dashboard pages can show desktop (not phone) stats.
//!
//! Battery and memory pressure come from platform probes (no extra deps):
//! - macOS: `pmset -g batt` (percent + AC/battery state) and
//!   `sysctl kern.memorystatus_level` (% memory available → pressure).
//! - Linux: `/sys/class/power_supply/*` and `/proc/pressure/memory`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sysinfo::{Disks, Networks, System};
use tokio::sync::broadcast;

use crate::protocol::{NetInterface, ServerMessage, StatsPayload};

const INTERVAL: Duration = Duration::from_secs(2);

/// Latest stats snapshot, mirrored for `GET /status` so desktop companion
/// apps can show a compact host meter without opening a WebSocket.
pub type SharedStats = Arc<Mutex<Option<ServerMessage>>>;

/// Spawn the sampler; returns the broadcast sender plus a shared cell holding
/// the most recent snapshot.
pub fn spawn_stats() -> (broadcast::Sender<ServerMessage>, SharedStats) {
    let (tx, _) = broadcast::channel(8);
    let out = tx.clone();
    let latest: SharedStats = Arc::new(Mutex::new(None));
    let cell = latest.clone();
    tokio::spawn(async move {
        let Ok(mut sys) = System::new_all() else {
            tracing::warn!("sysinfo unavailable — stats broadcast disabled");
            return;
        };
        sys.refresh_cpu_all();
        sys.refresh_memory();
        sys.refresh_cpu_usage(); // prime — first real sample needs two reads

        let host_model = host_model(&sys);
        let cpu_brand = sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .filter(|s| !s.is_empty());
        let physical_cores = System::physical_core_count().ok().map(|n| n as u32);
        let logical_cores = u32::try_from(sys.cpus().len()).ok().filter(|n| *n > 0);

        let mut prev_net: Option<HashMap<String, (u64, u64)>> = None;
        let mut last = Instant::now();

        loop {
            tokio::time::sleep(INTERVAL).await;
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f64().max(0.001);
            last = now;

            sys.refresh_cpu_usage();
            sys.refresh_memory();

            let disks = Disks::new_with_refreshed_list().ok();
            let disk = disks.as_ref().and_then(|ds| {
                ds.iter()
                    .find(|d| d.mount_point() == std::path::Path::new("/"))
                    .or_else(|| ds.iter().next())
            });
            let (disk_used, disk_total) = disk
                .map(|d| {
                    (
                        d.total_space().saturating_sub(d.available_space()),
                        d.total_space(),
                    )
                })
                .unwrap_or((0, 0));
            let disk_free = disk.map(|d| d.available_space());
            let disk_purgeable = disk_purgeable();
            let mem = mem_breakdown();
            let (load_avg_1, load_avg_5, load_avg_15) = load_averages();

            let networks = Networks::new_with_refreshed_list().ok();
            let mut totals: HashMap<String, (u64, u64)> = HashMap::new();
            if let Some(nets) = &networks {
                for (name, data) in nets {
                    totals.insert(
                        name.to_string_lossy().into_owned(),
                        (data.received(), data.transmitted()),
                    );
                }
            }
            let mut interfaces = Vec::new();
            let mut rx_total = 0u64;
            let mut tx_total = 0u64;
            for (name, (rx, tx)) in &totals {
                rx_total = rx_total.saturating_add(*rx);
                tx_total = tx_total.saturating_add(*tx);
                if let Some(prev) = prev_net.as_ref().and_then(|p| p.get(name)) {
                    interfaces.push(NetInterface {
                        name: name.clone(),
                        rx_rate: ((*rx).saturating_sub(prev.0) as f64 / dt) as u64,
                        tx_rate: ((*tx).saturating_sub(prev.1) as f64 / dt) as u64,
                    });
                }
            }
            interfaces.sort_by(|a, b| a.name.cmp(&b.name));
            prev_net = Some(totals);

            let (battery_percent, battery_state) = battery();
            let memory_pressure = memory_pressure();

            let snap = ServerMessage::Stats(Box::new(StatsPayload {
                cpu_percent: sys.global_cpu_usage(),
                mem_used: sys.used_memory(),
                mem_total: sys.total_memory(),
                swap_used: sys.used_swap(),
                swap_total: sys.total_swap(),
                disk_used,
                disk_total,
                net_rx_rate: interfaces.iter().map(|i| i.rx_rate).sum(),
                net_tx_rate: interfaces.iter().map(|i| i.tx_rate).sum(),
                net_interfaces: interfaces,
                uptime_secs: System::uptime().unwrap_or(0),
                battery_percent,
                battery_state,
                memory_pressure,
                host_model: host_model.clone(),
                cpu_brand: cpu_brand.clone(),
                physical_cores,
                logical_cores,
                load_avg_1,
                load_avg_5,
                load_avg_15,
                mem_active: mem.active,
                mem_wired: mem.wired,
                mem_compressed: mem.compressed,
                mem_cached: mem.cached,
                mem_inactive: mem.inactive,
                mem_free: mem.free,
                disk_free,
                disk_purgeable,
            }));
            if let Ok(mut guard) = cell.lock() {
                *guard = Some(snap.clone());
            }
            let _ = out.send(snap);
        }
    });
    (tx, latest)
}

// ---------- battery ----------

/// `(percent 0-100, state)` — `None` on desktops / when unreadable.
#[cfg(target_os = "macos")]
fn battery() -> (Option<f32>, Option<String>) {
    let Ok(out) = std::process::Command::new("pmset")
        .args(["-g", "batt"])
        .output()
    else {
        return (None, None);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    // "Now drawing from 'AC Power'" / "'Battery Power'"
    let on_ac = text.contains("AC Power");
    // "InternalBattery-0 (id=…)  87%; charging; …" / "discharging" / "charged"
    let mut percent = None;
    let mut state = None;
    for line in text.lines() {
        if !line.contains("Battery") && !line.contains("battery") {
            continue;
        }
        if let Some(pct) = line.split(';').next().and_then(|s| {
            s.split_whitespace()
                .find_map(|t| t.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()))
        }) {
            percent = Some(pct);
        }
        for word in ["charging", "discharging", "charged", "finishing charge"] {
            if line.contains(word) {
                state = Some(
                    if word == "charged" || word == "finishing charge" {
                        "full"
                    } else {
                        word
                    }
                    .to_string(),
                );
            }
        }
    }
    if percent.is_none() {
        return (None, None);
    }
    let state = state.or_else(|| Some(if on_ac { "ac".into() } else { "battery".into() }));
    (percent, state)
}

#[cfg(target_os = "linux")]
fn battery() -> (Option<f32>, Option<String>) {
    let base = std::path::Path::new("/sys/class/power_supply");
    let Ok(entries) = std::fs::read_dir(base) else {
        return (None, None);
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(kind) = std::fs::read_to_string(dir.join("type")) else {
            continue;
        };
        if !kind.trim().eq_ignore_ascii_case("battery") {
            continue;
        }
        let percent = std::fs::read_to_string(dir.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        let state = std::fs::read_to_string(dir.join("status"))
            .ok()
            .map(|s| s.trim().to_lowercase())
            .map(|s| match s.as_str() {
                "charging" => "charging",
                "discharging" => "discharging",
                "full" => "full",
                "not charging" => "full",
                _ => "unknown",
            })
            .map(str::to_string);
        return (percent, state);
    }
    (None, None)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn battery() -> (Option<f32>, Option<String>) {
    (None, None)
}

// ---------- memory pressure ----------

/// 0-100 pressure score. macOS: `kern.memorystatus_level` reports % memory
/// *available* (higher = healthier), so pressure = 100 - level. Linux:
/// `/proc/pressure/memory` `some avg10` (% of time tasks stalled on memory).
#[cfg(target_os = "macos")]
fn memory_pressure() -> Option<f32> {
    let out = std::process::Command::new("sysctl")
        .args(["-n", "kern.memorystatus_level"])
        .output()
        .ok()?;
    let level: f32 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some((100.0 - level).clamp(0.0, 100.0))
}

#[cfg(target_os = "linux")]
fn memory_pressure() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/pressure/memory").ok()?;
    // "some avg10=0.10 avg60=0.20 avg300=0.30 total=123"
    let some = text.lines().next()?;
    for field in some.split_whitespace() {
        if let Some(v) = field.strip_prefix("avg10=") {
            return v.parse::<f32>().ok();
        }
    }
    None
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn memory_pressure() -> Option<f32> {
    None
}

// ---------- host info ----------

/// Marketing/model identifier shown to clients.
#[cfg(target_os = "macos")]
fn host_model(_sys: &System) -> Option<String> {
    let out = std::process::Command::new("sysctl")
        .args(["-n", "hw.model"])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(target_os = "linux")]
fn host_model(_sys: &System) -> Option<String> {
    for path in [
        "/sys/devices/virtual/dmi/id/product_name",
        "/sys/class/dmi/id/product_name",
    ] {
        if let Ok(s) = std::fs::read_to_string(path) {
            let s = s.trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

#[cfg(windows)]
fn host_model(_sys: &System) -> Option<String> {
    // sysinfo exposes the full Windows edition string (e.g. "Microsoft
    // Windows 11 Pro") via long_os_version; name() is just "Windows".
    System::long_os_version()
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| System::name().ok().filter(|s| !s.is_empty()))
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn host_model(_sys: &System) -> Option<String> {
    None
}

/// 1/5/15-minute load averages. `sysinfo` reports them on unix; on Windows
/// the call fails and we report `None`.
fn load_averages() -> (Option<f64>, Option<f64>, Option<f64>) {
    match System::load_average() {
        Ok(avg) => (Some(avg.one), Some(avg.five), Some(avg.fifteen)),
        Err(_) => (None, None, None),
    }
}

// ---------- memory breakdown ----------

/// Byte counts for the memory detail rows; each field is platform-dependent.
#[derive(Default, Clone, Copy)]
struct MemBreakdown {
    active: Option<u64>,
    wired: Option<u64>,
    compressed: Option<u64>,
    cached: Option<u64>,
    inactive: Option<u64>,
    free: Option<u64>,
}

#[cfg(target_os = "macos")]
fn mem_breakdown() -> MemBreakdown {
    use std::sync::OnceLock;
    static PAGE_SIZE: OnceLock<u64> = OnceLock::new();
    let page_size = *PAGE_SIZE.get_or_init(|| {
        std::process::Command::new("sysctl")
            .args(["-n", "vm.pagesize"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
            .unwrap_or(4096)
    });
    let Ok(out) = std::process::Command::new("vm_stat").output() else {
        return MemBreakdown::default();
    };
    if !out.status.success() {
        return MemBreakdown::default();
    }
    let mut pages_free = 0u64;
    let mut pages_speculative = 0u64;
    let mut pages_inactive = 0u64;
    let mut b = MemBreakdown::default();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some((label, rest)) = line.split_once(':') else {
            continue;
        };
        let count: u64 = rest
            .trim()
            .trim_end_matches('.')
            .replace(',', "")
            .trim()
            .parse()
            .unwrap_or(0);
        let bytes = count.saturating_mul(page_size);
        match label.trim() {
            "Pages free" => pages_free = count,
            "Pages speculative" => pages_speculative = count,
            "Pages inactive" => pages_inactive = count,
            "Pages active" => b.active = Some(bytes),
            "Pages wired down" => b.wired = Some(bytes),
            "Pages occupied by compressor" => b.compressed = Some(bytes),
            "File-backed pages" => b.cached = Some(bytes),
            _ => {}
        }
    }
    if pages_free > 0 || pages_inactive > 0 {
        b.free = Some(pages_free.saturating_mul(page_size));
        // host_statistics-style inactive includes speculative pages.
        b.inactive = Some(
            pages_inactive
                .saturating_add(pages_speculative)
                .saturating_mul(page_size),
        );
    }
    b
}

#[cfg(target_os = "linux")]
fn mem_breakdown() -> MemBreakdown {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return MemBreakdown::default();
    };
    let mut map: HashMap<String, u64> = HashMap::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let kb: u64 = value
            .trim()
            .trim_end_matches("kB")
            .trim()
            .parse()
            .unwrap_or(0);
        map.insert(key.trim().to_string(), kb.saturating_mul(1024));
    }
    let get = |k: &str| map.get(k).copied();
    MemBreakdown {
        active: get("Active"),
        wired: get("Unevictable").map(|u| u.saturating_add(get("Mlocked").unwrap_or(0))),
        compressed: get("Zswapped"),
        cached: get("Cached").map(|c| c.saturating_add(get("Buffers").unwrap_or(0))),
        inactive: get("Inactive"),
        free: get("MemFree"),
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn mem_breakdown() -> MemBreakdown {
    MemBreakdown::default()
}

// ---------- disk detail ----------

/// APFS purgeable space via the compiled `opendeck-ctl` helper (`disk`
/// subcommand prints `purgeable<TAB>available<TAB>important`). Returns the
/// purgeable byte count; `None` on non-macOS or when unsupported.
#[cfg(target_os = "macos")]
fn disk_purgeable() -> Option<u64> {
    let out = crate::controls::ctl(&["disk"]).ok()?;
    out.lines().next()?.split('\t').next()?.trim().parse().ok()
}

#[cfg(not(target_os = "macos"))]
fn disk_purgeable() -> Option<u64> {
    None
}
