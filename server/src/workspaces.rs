//! Workspaces — save/restore window layouts, ported from omni macOS
//! (`OmniCore/Models|Services/Workspaces`). A workspace is a named snapshot of
//! on-screen windows: app identifier, optional title, target screen, and a
//! normalized rectangle (0...1 of the screen's *visible* frame, top-left
//! origin) so layouts survive resolution/monitor changes.
//!
//! Platform backends supply raw screen/window geometry in a shared
//! top-left-origin global pixel space; normalization and restore planning
//! live here so all platforms behave identically. macOS shells out to the
//! compiled `opendeck-ctl` Swift helper (`ws-perm`/`ws-list`/`ws-restore`)
//! for CGWindowList + Accessibility APIs; Linux uses `xdotool`/`xrandr`
//! (X11 only — Wayland reports unsupported); Windows uses an embedded
//! PowerShell helper (user32 P/Invoke).
//!
//! All endpoints are token-gated: saved workspaces contain window titles.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context;
use rand::distr::{Alphanumeric, SampleString};
use serde::{Deserialize, Serialize};

// ---------- persisted model ----------

/// Rectangle in 0...1 space relative to a screen's visible frame,
/// top-left origin, y growing downward.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NormalizedRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceWindow {
    pub id: String,
    /// Platform app identifier: bundle id (macOS), exe path/name (Linux,
    /// Windows).
    pub app: String,
    pub title: Option<String>,
    /// Backend screen id captured on; `None`/unknown falls back to the
    /// first screen at restore time.
    pub screen_id: Option<String>,
    pub zone: NormalizedRect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub windows: Vec<WorkspaceWindow>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreResult {
    pub launched: Vec<String>,
    pub failed_launch: Vec<String>,
    pub placed: usize,
    pub failed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    Granted,
    #[allow(dead_code)]
    Needed,
    Unsupported,
}

#[derive(Debug, Serialize)]
pub struct WorkspacesResponse {
    pub supported: bool,
    pub permission: Permission,
    pub workspaces: Vec<Workspace>,
}

// ---------- platform-agnostic geometry ----------

/// A display in global top-left-origin pixels. `x/y/w/h` is the full frame;
/// `vx/vy/vw/vh` the visible frame (menu bar / dock / panel insets removed).
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct ScreenInfo {
    id: String,
    name: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    vx: f64,
    vy: f64,
    vw: f64,
    vh: f64,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct RawWindow {
    pid: u32,
    app: String,
    title: Option<String>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// One restore instruction in absolute global pixels.
#[derive(Debug, Serialize)]
struct RestoreTarget {
    app: String,
    title: Option<String>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

trait Backend: Send + Sync {
    fn supported(&self) -> bool;
    fn permission(&self) -> Permission;
    /// Live screens + on-screen windows.
    fn list(&self) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String>;
    /// Launch missing apps and place windows at the absolute targets.
    fn restore(&self, targets: &[RestoreTarget]) -> Result<RestoreResult, String>;
}

// ---------- store ----------

pub type SharedStore = Arc<Mutex<WorkspaceStore>>;

pub struct WorkspaceStore {
    workspaces: Vec<Workspace>,
    path: PathBuf,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id() -> String {
    Alphanumeric
        .sample_string(&mut rand::rng(), 16)
        .to_lowercase()
}

impl WorkspaceStore {
    pub fn load() -> anyhow::Result<Self> {
        let dir = dirs::data_dir()
            .context("cannot determine user data directory")?
            .join("opendeck");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("workspaces.json");
        let workspaces = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        Ok(Self { workspaces, path })
    }

    /// In-memory-only store used when the data dir is unavailable.
    pub fn empty() -> Self {
        Self {
            workspaces: Vec::new(),
            path: PathBuf::new(),
        }
    }

    pub fn list(&self) -> Vec<Workspace> {
        self.workspaces.clone()
    }

    pub fn get(&self, id: &str) -> Option<Workspace> {
        self.workspaces.iter().find(|w| w.id == id).cloned()
    }

    fn persist(&self) -> anyhow::Result<()> {
        let text = serde_json::to_string_pretty(&self.workspaces)?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn save(&mut self, name: &str, windows: Vec<WorkspaceWindow>) -> anyhow::Result<Workspace> {
        let t = now();
        let ws = Workspace {
            id: new_id(),
            name: name.to_string(),
            windows,
            created_at: t,
            updated_at: t,
        };
        self.workspaces.push(ws.clone());
        self.persist()?;
        Ok(ws)
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.workspaces.len();
        self.workspaces.retain(|w| w.id != id);
        if self.workspaces.len() != before {
            let _ = self.persist();
            true
        } else {
            false
        }
    }
}

// ---------- shared capture/restore planning ----------

fn screen_containing(x: f64, y: f64, screens: &[ScreenInfo]) -> Option<usize> {
    screens
        .iter()
        .position(|s| x >= s.x && x < s.x + s.w && y >= s.y && y < s.y + s.h)
}

fn capture_windows(
    backend: &dyn Backend,
) -> Result<(Vec<ScreenInfo>, Vec<WorkspaceWindow>), String> {
    let (screens, raw) = backend.list()?;
    let mut windows = Vec::new();
    for w in raw {
        let cx = w.x + w.w / 2.0;
        let cy = w.y + w.h / 2.0;
        let Some(idx) = screen_containing(cx, cy, &screens) else {
            continue;
        };
        let s = &screens[idx];
        if s.vw <= 0.0 || s.vh <= 0.0 {
            continue;
        }
        windows.push(WorkspaceWindow {
            id: new_id(),
            app: w.app,
            title: w.title.filter(|t| !t.is_empty()),
            screen_id: Some(s.id.clone()),
            zone: NormalizedRect {
                x: (w.x - s.vx) / s.vw,
                y: (w.y - s.vy) / s.vh,
                width: w.w / s.vw,
                height: w.h / s.vh,
            },
        });
    }
    Ok((screens, windows))
}

/// Convert a saved workspace into absolute-pixel restore targets using the
/// *current* screens. Rules whose screen is gone fall back to the first
/// display (omni `targetScreen` parity).
fn plan_targets(ws: &Workspace, screens: &[ScreenInfo]) -> Result<Vec<RestoreTarget>, String> {
    if screens.is_empty() {
        return Err("no displays detected".into());
    }
    let mut out = Vec::with_capacity(ws.windows.len());
    for rule in &ws.windows {
        let s = rule
            .screen_id
            .as_ref()
            .and_then(|id| screens.iter().find(|s| &s.id == id))
            .unwrap_or(&screens[0]);
        out.push(RestoreTarget {
            app: rule.app.clone(),
            title: rule.title.clone(),
            x: s.vx + rule.zone.x * s.vw,
            y: s.vy + rule.zone.y * s.vh,
            w: rule.zone.width * s.vw,
            h: rule.zone.height * s.vh,
        });
    }
    Ok(out)
}

// ---------- public API used by handlers ----------

fn backend() -> &'static dyn Backend {
    platform::backend()
}

pub fn status() -> WorkspacesResponse {
    WorkspacesResponse {
        supported: backend().supported(),
        permission: backend().permission(),
        workspaces: Vec::new(), // filled by handler from the store
    }
}

pub fn capture(store: &mut WorkspaceStore, name: &str) -> Result<Workspace, String> {
    let (_screens, windows) = capture_windows(backend())?;
    let name = if name.trim().is_empty() {
        format!("Workspace {}", store.list().len() + 1)
    } else {
        name.trim().to_string()
    };
    store
        .save(&name, windows)
        .map_err(|e| format!("failed to save workspace: {e}"))
}

pub fn restore(store: &WorkspaceStore, id: &str) -> Result<RestoreResult, String> {
    let ws = store
        .get(id)
        .ok_or_else(|| "workspace not found".to_string())?;
    let (screens, _) = backend().list()?;
    let targets = plan_targets(&ws, &screens)?;
    backend().restore(&targets)
}

// ---------- macOS backend (opendeck-ctl Swift helper) ----------

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use serde_json::{Value, json};

    struct MacBackend;

    fn f64v(v: &Value, key: &str) -> f64 {
        v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
    }

    fn parse_list(out: &str) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String> {
        let v: Value = serde_json::from_str(out).map_err(|e| e.to_string())?;
        let screens = v
            .get("screens")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|s| ScreenInfo {
                id: s.get("id").map(|i| i.to_string()).unwrap_or_default(),
                name: s
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                x: f64v(s, "x"),
                y: f64v(s, "y"),
                w: f64v(s, "w"),
                h: f64v(s, "h"),
                vx: f64v(s, "vx"),
                vy: f64v(s, "vy"),
                vw: f64v(s, "vw"),
                vh: f64v(s, "vh"),
            })
            .collect();
        let windows = v
            .get("windows")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|w| {
                Some(RawWindow {
                    pid: w.get("pid").and_then(Value::as_u64)? as u32,
                    app: w.get("app").and_then(Value::as_str)?.to_string(),
                    title: w.get("title").and_then(Value::as_str).map(str::to_string),
                    x: f64v(w, "x"),
                    y: f64v(w, "y"),
                    w: f64v(w, "w"),
                    h: f64v(w, "h"),
                })
            })
            .collect();
        Ok((screens, windows))
    }

    impl Backend for MacBackend {
        fn supported(&self) -> bool {
            true
        }

        fn permission(&self) -> Permission {
            match crate::controls::ctl(&["ws-perm"]) {
                Ok(out) if out.trim() == "trusted" => Permission::Granted,
                Ok(_) => Permission::Needed,
                Err(e) => {
                    tracing::warn!("workspaces: ws-perm failed: {e}");
                    Permission::Unsupported
                }
            }
        }

        fn list(&self) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String> {
            let out = crate::controls::ctl(&["ws-list"])?;
            parse_list(&out)
        }

        fn restore(&self, targets: &[RestoreTarget]) -> Result<RestoreResult, String> {
            let plan = json!({
                "targets": targets
                    .iter()
                    .map(|t| json!({
                        "app": t.app, "title": t.title,
                        "x": t.x, "y": t.y, "w": t.w, "h": t.h,
                    }))
                    .collect::<Vec<_>>()
            });
            let path =
                std::env::temp_dir().join(format!("opendeck-ws-{}.json", std::process::id()));
            std::fs::write(&path, plan.to_string()).map_err(|e| e.to_string())?;
            let result = crate::controls::ctl(&["ws-restore", path.to_str().unwrap_or("")]);
            let _ = std::fs::remove_file(&path);
            let out = result?;
            let v: Value = serde_json::from_str(out.trim()).map_err(|e| e.to_string())?;
            Ok(RestoreResult {
                launched: strings(&v, "launched"),
                failed_launch: strings(&v, "failed_launch"),
                placed: v.get("placed").and_then(Value::as_u64).unwrap_or(0) as usize,
                failed: v.get("failed").and_then(Value::as_u64).unwrap_or(0) as usize,
            })
        }
    }

    fn strings(v: &Value, key: &str) -> Vec<String> {
        v.get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn backend() -> &'static dyn Backend {
        static B: MacBackend = MacBackend;
        &B
    }
}

// ---------- Linux backend (xdotool / xrandr, X11 only) ----------

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;
    use std::collections::HashMap;
    use std::process::Command;

    struct LinuxBackend;

    fn sh(program: &str, args: &[&str]) -> Result<String, String> {
        let out = Command::new(program)
            .args(args)
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "{program} {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    fn is_wayland() -> bool {
        match std::env::var("XDG_SESSION_TYPE") {
            Ok(v) => v.eq_ignore_ascii_case("wayland"),
            // Session type unknown: only Wayland when there is no X display
            // (WAYLAND_DISPLAY can linger in XWayland-capable X11 sessions).
            Err(_) => std::env::var("WAYLAND_DISPLAY").is_ok() && std::env::var("DISPLAY").is_err(),
        }
    }

    fn x11() -> bool {
        !is_wayland() && std::env::var("DISPLAY").is_ok()
    }

    /// Parse `xrandr` connected outputs: `NAME connected WxH+X+Y ...`.
    /// The resolution may carry `*` (preferred) or `@` (scaled) markers.
    fn screens() -> Result<Vec<ScreenInfo>, String> {
        let out = sh("xrandr", &["--query"])?;
        let mut list = Vec::new();
        for line in out.lines() {
            let mut it = line.split_whitespace();
            let Some(name) = it.next() else { continue };
            if it.next() != Some("connected") {
                continue;
            }
            let Some(geom) = it.next() else { continue };
            // geom like 1920x1080+0+0 or 1920x1080*+0+0
            let cleaned = geom.replace(['*', '@'], "");
            let mut parts = cleaned.split(['x', '+']);
            let (Some(w), Some(h)) = (
                parts.next().and_then(|v| v.parse::<f64>().ok()),
                parts.next().and_then(|v| v.parse::<f64>().ok()),
            ) else {
                continue;
            };
            let x = parts
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let y = parts
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            list.push(ScreenInfo {
                id: name.to_string(),
                name: name.to_string(),
                x,
                y,
                w,
                h,
                vx: x,
                vy: y,
                vw: w,
                vh: h,
            });
        }
        if list.is_empty() {
            // Fallback: single screen from xdpyinfo-style geometry.
            let geo = sh("xdotool", &["getdisplaygeometry"])?;
            let mut it = geo.split_whitespace();
            let w = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            let h = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            if w > 0.0 && h > 0.0 {
                list.push(ScreenInfo {
                    id: "default".into(),
                    name: "default".into(),
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                    vx: 0.0,
                    vy: 0.0,
                    vw: w,
                    vh: h,
                });
            }
        }
        Ok(list)
    }

    /// exe path for a pid (best app identity we can launch again).
    fn app_for_pid(pid: u32) -> String {
        std::fs::read_link(format!("/proc/{pid}/exe"))
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| {
                sh("ps", &["-p", &pid.to_string(), "-o", "comm="])
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            })
    }

    fn list_windows() -> Result<Vec<RawWindow>, String> {
        let ids = sh("xdotool", &["search", "--onlyvisible", "--name", ".*"])?;
        let mut out = Vec::new();
        for id in ids.lines() {
            let id = id.trim();
            if id.is_empty() {
                continue;
            }
            let Ok(pid_s) = sh("xdotool", &["getwindowpid", id]) else {
                continue;
            };
            let Ok(pid) = pid_s.trim().parse::<u32>() else {
                continue;
            };
            if pid == std::process::id() {
                continue;
            }
            let title = sh("xdotool", &["getwindowname", id])
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let Ok(geo) = sh("xdotool", &["getwindowgeometry", "--shell", id]) else {
                continue;
            };
            let mut x = 0.0;
            let mut y = 0.0;
            let mut w = 0.0;
            let mut h = 0.0;
            for line in geo.lines() {
                if let Some(v) = line.strip_prefix("X=") {
                    x = v.trim().parse().unwrap_or(0.0);
                } else if let Some(v) = line.strip_prefix("Y=") {
                    y = v.trim().parse().unwrap_or(0.0);
                } else if let Some(v) = line.strip_prefix("WIDTH=") {
                    w = v.trim().parse().unwrap_or(0.0);
                } else if let Some(v) = line.strip_prefix("HEIGHT=") {
                    h = v.trim().parse().unwrap_or(0.0);
                }
            }
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            out.push(RawWindow {
                pid,
                app: app_for_pid(pid),
                title,
                x,
                y,
                w,
                h,
            });
        }
        Ok(out)
    }

    /// Window ids belonging to a pid.
    fn windows_for_pid(pid: u32) -> Vec<String> {
        sh("xdotool", &["search", "--pid", &pid.to_string()])
            .map(|s| {
                s.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn window_title(id: &str) -> Option<String> {
        sh("xdotool", &["getwindowname", id])
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    impl Backend for LinuxBackend {
        fn supported(&self) -> bool {
            x11()
        }

        fn permission(&self) -> Permission {
            if x11() {
                Permission::Granted
            } else {
                Permission::Unsupported
            }
        }

        fn list(&self) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String> {
            if !x11() {
                return Err("window management requires an X11 session".into());
            }
            Ok((screens()?, list_windows()?))
        }

        fn restore(&self, targets: &[RestoreTarget]) -> Result<RestoreResult, String> {
            if !x11() {
                return Err("window management requires an X11 session".into());
            }
            let mut result = RestoreResult {
                launched: vec![],
                failed_launch: vec![],
                placed: 0,
                failed: 0,
            };
            let mut grouped: HashMap<String, Vec<&RestoreTarget>> = HashMap::new();
            for t in targets {
                grouped.entry(t.app.clone()).or_default().push(t);
            }
            for (app, rules) in grouped {
                // Find a running window set for this app; if none, launch.
                let mut pids: Vec<u32> = list_windows()?
                    .iter()
                    .filter(|w| w.app == app)
                    .map(|w| w.pid)
                    .collect();
                pids.sort_unstable();
                pids.dedup();
                if pids.is_empty() {
                    if !launch_app(&app) {
                        result.failed_launch.push(app.clone());
                        result.failed += rules.len();
                        continue;
                    }
                    result.launched.push(app.clone());
                    // Wait for a window owned by the new process.
                    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                    while std::time::Instant::now() < deadline {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        pids = list_windows()?
                            .iter()
                            .filter(|w| w.app == app)
                            .map(|w| w.pid)
                            .collect();
                        pids.sort_unstable();
                        pids.dedup();
                        if !pids.is_empty() {
                            break;
                        }
                    }
                }
                if pids.is_empty() {
                    result.failed += rules.len();
                    continue;
                }
                let mut wids: Vec<String> = pids.iter().flat_map(|p| windows_for_pid(*p)).collect();
                wids.sort();
                wids.dedup();
                std::thread::sleep(std::time::Duration::from_millis(300));
                if wids.is_empty() {
                    result.failed += rules.len();
                    continue;
                }
                for (i, rule) in rules.iter().enumerate() {
                    let wid = match &rule.title {
                        Some(title) => wids
                            .iter()
                            .find(|w| window_title(w).as_deref() == Some(title.as_str()))
                            .or_else(|| wids.first())
                            .cloned(),
                        None => wids.get(i.min(wids.len() - 1)).cloned(),
                    };
                    let Some(wid) = wid else {
                        result.failed += 1;
                        continue;
                    };
                    let ok = sh(
                        "xdotool",
                        &[
                            "windowmove",
                            &wid,
                            &rule.x.round().to_string(),
                            &rule.y.round().to_string(),
                        ],
                    )
                    .and_then(|_| {
                        sh(
                            "xdotool",
                            &[
                                "windowsize",
                                &wid,
                                &rule.w.round().to_string(),
                                &rule.h.round().to_string(),
                            ],
                        )
                    })
                    .is_ok();
                    if ok {
                        result.placed += 1;
                    } else {
                        result.failed += 1;
                    }
                }
            }
            Ok(result)
        }
    }

    /// Launch an app by exe path; fall back to `gtk-launch`/`dex`-style name.
    fn launch_app(app: &str) -> bool {
        let path = std::path::Path::new(app);
        if path.is_absolute() && path.exists() {
            return Command::new("setsid")
                .arg(app)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok();
        }
        // Bare name: try PATH lookup.
        Command::new("setsid")
            .arg("sh")
            .arg("-c")
            .arg(format!("nohup {} >/dev/null 2>&1 &", shell_quote(app)))
            .spawn()
            .is_ok()
    }

    fn shell_quote(s: &str) -> String {
        format!("'{}'", s.replace('\'', "'\\''"))
    }

    pub fn backend() -> &'static dyn Backend {
        static B: LinuxBackend = LinuxBackend;
        &B
    }
}

// ---------- Windows backend (embedded PowerShell helper) ----------

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::io::Write;
    use std::process::Command;

    struct WinBackend;

    const SCRIPT: &str = include_str!("opendeck-ws.ps1");

    fn script_path() -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join("opendeck-ws");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("opendeck-ws.ps1");
        if !path.exists() {
            let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
            f.write_all(SCRIPT.as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(path)
    }

    fn run_ps(args: &[&str]) -> Result<String, String> {
        let script = script_path()?;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script)
        .args(args);
        let out = cmd.output().map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        if !out.status.success() {
            return Err(format!(
                "powershell failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(stdout)
    }

    fn f64v(v: &serde_json::Value, key: &str) -> f64 {
        v.get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    }

    fn parse_list(out: &str) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String> {
        let v: serde_json::Value = serde_json::from_str(out.trim()).map_err(|e| e.to_string())?;
        let screens = v
            .get("screens")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|s| ScreenInfo {
                id: s
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                name: s
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                x: f64v(s, "x"),
                y: f64v(s, "y"),
                w: f64v(s, "w"),
                h: f64v(s, "h"),
                vx: f64v(s, "vx"),
                vy: f64v(s, "vy"),
                vw: f64v(s, "vw"),
                vh: f64v(s, "vh"),
            })
            .collect();
        let windows = v
            .get("windows")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|w| {
                Some(RawWindow {
                    pid: w.get("pid").and_then(serde_json::Value::as_u64)? as u32,
                    app: w
                        .get("app")
                        .and_then(serde_json::Value::as_str)?
                        .to_string(),
                    title: w
                        .get("title")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    x: f64v(w, "x"),
                    y: f64v(w, "y"),
                    w: f64v(w, "w"),
                    h: f64v(w, "h"),
                })
            })
            .collect();
        Ok((screens, windows))
    }

    impl Backend for WinBackend {
        fn supported(&self) -> bool {
            true
        }

        fn permission(&self) -> Permission {
            Permission::Granted
        }

        fn list(&self) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String> {
            parse_list(&run_ps(&["-Mode", "list"])?).map_err(Into::into)
        }

        fn restore(&self, targets: &[RestoreTarget]) -> Result<RestoreResult, String> {
            let plan = serde_json::json!({
                "targets": targets
                    .iter()
                    .map(|t| serde_json::json!({
                        "app": t.app, "title": t.title,
                        "x": t.x, "y": t.y, "w": t.w, "h": t.h,
                    }))
                    .collect::<Vec<_>>()
            });
            let path =
                std::env::temp_dir().join(format!("opendeck-ws-plan-{}.json", std::process::id()));
            std::fs::write(&path, plan.to_string()).map_err(|e| e.to_string())?;
            let path_arg = path.to_string_lossy().to_string();
            let result = run_ps(&["-Mode", "restore", "-Plan", &path_arg]);
            let _ = std::fs::remove_file(&path);
            let out = result?;
            let v: serde_json::Value =
                serde_json::from_str(out.trim()).map_err(|e| e.to_string())?;
            Ok(RestoreResult {
                launched: v
                    .get("launched")
                    .and_then(serde_json::Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                failed_launch: v
                    .get("failed_launch")
                    .and_then(serde_json::Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                placed: v
                    .get("placed")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0) as usize,
                failed: v
                    .get("failed")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0) as usize,
            })
        }
    }

    pub fn backend() -> &'static dyn Backend {
        static B: WinBackend = WinBackend;
        &B
    }
}

#[cfg(not(any(
    target_os = "macos",
    all(unix, not(target_os = "macos")),
    target_os = "windows"
)))]
mod platform {
    use super::*;

    struct NullBackend;
    impl Backend for NullBackend {
        fn supported(&self) -> bool {
            false
        }
        fn permission(&self) -> Permission {
            Permission::Unsupported
        }
        fn list(&self) -> Result<(Vec<ScreenInfo>, Vec<RawWindow>), String> {
            Err("unsupported platform".into())
        }
        fn restore(&self, _t: &[RestoreTarget]) -> Result<RestoreResult, String> {
            Err("unsupported platform".into())
        }
    }
    pub fn backend() -> &'static dyn Backend {
        static B: NullBackend = NullBackend;
        &B
    }
}
