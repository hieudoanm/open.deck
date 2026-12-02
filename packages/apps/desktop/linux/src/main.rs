//! open-deck (Linux): GTK4 + libadwaita front-end for `open-deck-server`.
//!
//! Locates the companion server binary, launches it, scrapes the pairing
//! token from its stdout, and polls `/status` for live stats.
//!
//! Worker threads never touch GTK widgets: they post `UiMsg`s over an
//! `std::sync::mpsc` channel that a 50ms glib timeout drains on the main loop.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

// ---------------------------------------------------------------------------
// Messages posted from worker threads to the GTK main loop
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum UiMsg {
    Log(String),
    /// Pairing token scraped from server stdout.
    Token(String),
    /// Monitor line scraped from server stdout ("1920x1080 @ 15fps").
    Monitor(String),
    /// Server process exited.
    Exited(i32),
    /// Server process was spawned successfully.
    Spawned,
    /// Spawn failed.
    SpawnFailed(String),
}

// ---------------------------------------------------------------------------
// Shared server state (cross-thread)
// ---------------------------------------------------------------------------

struct Shared {
    child: Mutex<Option<Child>>,
}

fn locate_server() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(p) = std::env::var("OPENSDECK_SERVER") {
        if !p.is_empty() {
            candidates.push(PathBuf::from(p));
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("open-deck-server"));
        }
    }

    if let Ok(path_env) = std::env::var("PATH") {
        for dir in path_env.split(':') {
            candidates.push(PathBuf::from(dir).join("open-deck-server"));
        }
    }

    // Repo dev builds: walk up from cwd looking for target/*/open-deck-server.
    if let Ok(cwd) = std::env::current_dir() {
        let mut dir = cwd.as_path();
        for _ in 0..6 {
            for profile in ["release", "debug"] {
                candidates.push(dir.join(format!("target/{profile}/open-deck-server")));
            }
            match dir.parent() {
                Some(p) => dir = p,
                None => break,
            }
        }
    }

    candidates.into_iter().find(|p| is_executable(p))
}

fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_file()
        && path
            .metadata()
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

/// Minimal HTTP GET against a server path. Every API endpoint requires the
/// pairing token, passed as `?token=`. Returns the body, or None.
fn fetch_path(port: u16, path: &str, token: &str) -> Option<String> {
    let addr = format!("127.0.0.1:{port}");
    let mut stream =
        TcpStream::connect_timeout(&addr.parse().ok()?, Duration::from_millis(800)).ok()?;
    stream
        .write_all(
            format!(
                "GET {path}?token={token} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
            )
            .as_bytes(),
        )
        .ok()?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf).ok()?;
    buf.split("\r\n\r\n").nth(1).map(str::to_string)
}

fn fetch_status(port: u16, token: &str) -> Option<String> {
    fetch_path(port, "/status", token)
}

/// Minimal HTTP POST (empty or small JSON body) against a server path.
fn http_post(port: u16, path_and_query: &str, body: Option<&str>) -> bool {
    let addr = format!("127.0.0.1:{port}");
    let Ok(sockaddr) = addr.parse() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&sockaddr, Duration::from_millis(800)) else {
        return false;
    };
    let payload = body.unwrap_or("");
    let req = format!(
        "POST {path_and_query} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).is_ok()
}

/// Best-effort LAN IPv4 via the UDP-connect trick (no packets are sent).
fn lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?; // TEST-NET-1
    let ip = socket.local_addr().ok()?.ip().to_string();
    if ip.starts_with("127.") {
        None
    } else {
        Some(ip)
    }
}

/// Render a QR code as a standalone SVG string (no extra deps beyond `qrcode`).
fn render_qr_svg(payload: &str) -> Option<String> {
    let code = qrcode::QrCode::new(payload.as_bytes()).ok()?;
    Some(
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .build(),
    )
}

fn json_u64(body: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\":");
    let start = body.find(&pat)? + pat.len();
    let digits: String = body[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

fn json_f64(body: &str, key: &str) -> Option<f64> {
    let pat = format!("\"{key}\":");
    let start = body.find(&pat)? + pat.len();
    let num: String = body[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    num.parse().ok()
}

fn json_string(body: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":\"");
    let start = body.find(&pat)? + pat.len();
    let end = body[start..].find('"')? + start;
    Some(body[start..end].to_string())
}

/// Split a top-level JSON array of objects into raw object bodies.
fn json_objects(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = None;
    for (i, c) in body.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start {
                        out.push(&body[s..=i]);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Parse `GET /devices` → [(id, name, addr)].
fn json_devices(body: &str) -> Vec<(u64, String, String)> {
    json_objects(body)
        .into_iter()
        .filter_map(|obj| {
            Some((
                json_u64(obj, "id")?,
                json_string(obj, "name").unwrap_or_else(|| "device".into()),
                json_string(obj, "addr").unwrap_or_default(),
            ))
        })
        .collect()
}

/// Parse `GET /actions` → [(name, detail)].
fn json_actions(body: &str) -> Vec<(String, String)> {
    json_objects(body)
        .into_iter()
        .filter_map(|obj| {
            let name = json_string(obj, "name")?;
            let detail = json_string(obj, "detail")
                .or_else(|| json_string(obj, "kind"))
                .unwrap_or_default();
            Some((name, detail))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// UI helpers
// ---------------------------------------------------------------------------

fn action_row(title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(title);
    row.set_subtitle(subtitle);
    row
}

fn spin_row(title: &str, lo: f64, hi: f64, value: f64) -> (adw::ActionRow, gtk4::SpinButton) {
    let spin = gtk4::SpinButton::with_range(lo, hi, 1.0);
    spin.set_value(value);
    spin.set_width_request(90);
    spin.set_halign(gtk4::Align::End);
    let row = adw::ActionRow::new();
    row.set_title(title);
    row.add_suffix(&spin);
    (row, spin)
}

fn set_running_ui(running: bool, toggle: &gtk4::Button, state_row: &adw::ActionRow) {
    if running {
        toggle.set_label("Stop");
        toggle.remove_css_class("suggested-action");
        toggle.add_css_class("destructive-action");
    } else {
        toggle.set_label("Start");
        toggle.remove_css_class("destructive-action");
        toggle.add_css_class("suggested-action");
    }
    state_row.set_subtitle(if running { "Running" } else { "Stopped" });
}

fn build_ui(app: &adw::Application) -> adw::Window {
    let window = adw::Window::new();
    window.set_application(Some(app));
    window.set_title(Some("OpenDeck"));
    window.set_default_size(560, 760);

    let header = gtk4::HeaderBar::new();
    let title = adw::WindowTitle::new("OpenDeck", "Steam Deck companion");
    header.set_title_widget(Some(&title));

    let toggle = gtk4::Button::with_label("Start");
    toggle.add_css_class("suggested-action");
    header.pack_end(&toggle);

    let apps_button = gtk4::Button::from_icon_name("org.gnome.software.symbolic");
    apps_button.set_tooltip_text(Some("Applications"));
    apps_button.set_valign(gtk4::Align::Center);
    header.pack_end(&apps_button);
    window.set_titlebar(Some(&header));

    let shared = Arc::new(Shared {
        child: Mutex::new(None),
    });

    // ---- Status group ----
    let binary_path = locate_server();
    let binary_row = action_row(
        "Server binary",
        &binary_path
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| {
                "not found — build crates/open-deck-server/ or set OPENSDECK_SERVER".into()
            }),
    );
    let state_row = action_row("State", "Stopped");
    let clients_row = action_row("Connected devices", "0");
    let monitor_row = action_row("Monitor", "—");
    let host_row = action_row("Host", "—");

    let status_group = adw::PreferencesGroup::new();
    status_group.set_title("Status");
    for row in [
        &binary_row,
        &state_row,
        &clients_row,
        &monitor_row,
        &host_row,
    ] {
        status_group.add(row);
    }

    // ---- Pairing group ----
    let token_row = action_row("Pairing token", "start the server to generate one");
    let copy = gtk4::Button::from_icon_name("edit-copy-symbolic");
    copy.set_tooltip_text(Some("Copy token"));
    copy.set_valign(gtk4::Align::Center);
    token_row.add_suffix(&copy);

    let qr_picture = gtk4::Picture::new();
    qr_picture.set_size_request(160, 160);
    qr_picture.set_valign(gtk4::Align::Center);
    qr_picture.set_visible(false);
    let qr_row = adw::ActionRow::new();
    qr_row.set_title("Scan to pair");
    qr_row.add_suffix(&qr_picture);

    let pairing_group = adw::PreferencesGroup::new();
    pairing_group.set_title("Pairing");
    pairing_group.add(&token_row);
    pairing_group.add(&qr_row);

    // ---- Settings group ----
    let (port_row, port_spin) = spin_row("Port", 1.0, 65535.0, 47821.0);
    let (fps_row, fps_spin) = spin_row("Frame rate (fps)", 1.0, 60.0, 15.0);
    let (quality_row, quality_spin) = spin_row("JPEG quality", 1.0, 100.0, 70.0);
    let (width_row, width_spin) = spin_row("Max stream width", 320.0, 7680.0, 1280.0);

    let token_entry = gtk4::Entry::new();
    token_entry.set_placeholder_text(Some("auto-generate"));
    token_entry.set_width_request(160);
    token_entry.set_halign(gtk4::Align::End);
    let custom_token_row = adw::ActionRow::new();
    custom_token_row.set_title("Pairing token (optional)");
    custom_token_row.add_suffix(&token_entry);

    let settings_group = adw::PreferencesGroup::new();
    settings_group.set_title("Server settings");
    settings_group.add(&port_row);
    settings_group.add(&fps_row);
    settings_group.add(&quality_row);
    settings_group.add(&width_row);
    settings_group.add(&custom_token_row);

    // Token shared with click handlers (copy button, action buttons).
    let token_store = std::rc::Rc::new(std::cell::RefCell::new(String::new()));

    // ---- Devices group (rebuilt by the status poller) ----
    let devices_group = adw::PreferencesGroup::new();
    devices_group.set_title("Devices");
    let devices_empty = action_row("No devices connected.", "");
    devices_group.add(&devices_empty);
    devices_empty.set_visible(true);
    let devices_rows: std::rc::Rc<std::cell::RefCell<Vec<adw::ActionRow>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    // ---- Actions group (rebuilt by the status poller) ----
    let actions_group = adw::PreferencesGroup::new();
    actions_group.set_title("Actions");
    let actions_empty = action_row("No actions available.", "");
    actions_group.add(&actions_empty);
    actions_empty.set_visible(true);
    let action_buttons: std::rc::Rc<std::cell::RefCell<Vec<gtk4::Button>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    // ---- Log ----
    let log_view = gtk4::TextView::new();
    log_view.set_editable(false);
    log_view.set_monospace(true);
    log_view.set_cursor_visible(false);
    log_view.set_top_margin(8);
    log_view.set_bottom_margin(8);
    log_view.set_left_margin(8);
    log_view.set_right_margin(8);

    let scrolled = gtk4::ScrolledWindow::new();
    scrolled.set_child(Some(&log_view));
    scrolled.set_vexpand(true);
    scrolled.set_size_request(-1, 120);

    let log_frame = gtk4::Frame::new(Some("Log"));
    log_frame.set_child(Some(&scrolled));

    // ---- Layout ----
    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);
    content.append(&status_group);
    content.append(&pairing_group);
    content.append(&devices_group);
    content.append(&actions_group);
    content.append(&settings_group);
    content.append(&log_frame);

    // ---- Main-loop message pump ----
    // Worker threads send UiMsg over an std mpsc channel; a short glib
    // timeout drains it on the main thread and applies widget updates.
    let (ui_tx, ui_rx) = std::sync::mpsc::channel::<UiMsg>();

    {
        let state_row_msg = state_row.clone();
        let token_row_msg = token_row.clone();
        let monitor_row_msg = monitor_row.clone();
        let toggle_msg = toggle.clone();
        let log_buffer = log_view.buffer();
        let shared_msg = shared.clone();
        let token_store_msg = token_store.clone();
        let port_spin_msg = port_spin.clone();
        let qr_pic_msg = qr_picture.clone();
        glib::timeout_add_local(Duration::from_millis(50), move || {
            while let Ok(msg) = ui_rx.try_recv() {
                match msg {
                    UiMsg::Log(line) => {
                        let mut end = log_buffer.end_iter();
                        log_buffer.insert(&mut end, &format!("{line}\n"));
                    }
                    UiMsg::Token(tok) => {
                        *token_store_msg.borrow_mut() = tok.clone();
                        token_row_msg.set_subtitle(&tok);
                        if let Some(ip) = lan_ip() {
                            let port = port_spin_msg.value() as u16;
                            // tls_port = server TLS port (defaults to
                            // --port + 1) for wss/https pairing.
                            let payload = format!(
                                "opendeck://connect?host={ip}&port={port}&tls_port={}&token={tok}",
                                port.saturating_add(1)
                            );
                            if let Some(svg) = render_qr_svg(&payload) {
                                let path = std::env::temp_dir()
                                    .join(format!("opendeck-qr-{}.svg", std::process::id()));
                                if std::fs::write(&path, svg).is_ok() {
                                    if let Some(s) = path.to_str() {
                                        qr_pic_msg.set_filename(Some(s));
                                        qr_pic_msg.set_visible(true);
                                    }
                                }
                            }
                        }
                    }
                    UiMsg::Monitor(value) => {
                        monitor_row_msg.set_subtitle(&value);
                    }
                    UiMsg::Spawned => {
                        set_running_ui(true, &toggle_msg, &state_row_msg);
                    }
                    UiMsg::SpawnFailed(err) => {
                        state_row_msg.set_subtitle(&format!("error: {err}"));
                    }
                    UiMsg::Exited(code) => {
                        *shared_msg.child.lock().unwrap() = None;
                        set_running_ui(false, &toggle_msg, &state_row_msg);
                        state_row_msg.set_subtitle(&format!("Exited (status {code})"));
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // ---- Status / devices / actions polling (every 2s, main thread) ----
    {
        let port_spin_poll = port_spin.clone();
        let clients_row_poll = clients_row.clone();
        let monitor_row_poll = monitor_row.clone();
        let host_row_poll = host_row.clone();
        let devices_group_poll = devices_group.clone();
        let devices_empty_poll = devices_empty.clone();
        let devices_rows_poll = devices_rows.clone();
        let actions_group_poll = actions_group.clone();
        let actions_empty_poll = actions_empty.clone();
        let action_buttons_poll = action_buttons.clone();
        let token_store_poll = token_store.clone();
        let last_devices = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let last_actions = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        glib::timeout_add_local(Duration::from_secs(2), move || {
            let port = port_spin_poll.value() as u16;
            let token = token_store_poll.borrow().clone();
            if let Some(body) = fetch_status(port, &token) {
                if let Some(n) = json_u64(&body, "clients") {
                    let row = clients_row_poll.clone();
                    glib::idle_add_local_once(move || {
                        row.set_subtitle(&n.to_string());
                    });
                }
                if let (Some(w), Some(h)) = (
                    json_u64(&body, "desktop_width"),
                    json_u64(&body, "desktop_height"),
                ) {
                    let row = monitor_row_poll.clone();
                    glib::idle_add_local_once(move || {
                        row.set_subtitle(&format!("{w}x{h}"));
                    });
                }

                // Compact host meter from the embedded stats snapshot.
                let cpu = json_f64(&body, "cpu_percent");
                let mem_used = json_u64(&body, "mem_used");
                let mem_total = json_u64(&body, "mem_total");
                let disk_used = json_u64(&body, "disk_used");
                let disk_total = json_u64(&body, "disk_total");
                if cpu.is_some() || mem_total.is_some() || disk_total.is_some() {
                    let cpu_txt = cpu
                        .map(|v| format!("CPU {:.0}%", v))
                        .unwrap_or_else(|| "CPU –".into());
                    let mem_txt = match (mem_used, mem_total) {
                        (Some(u), Some(t)) if t > 0 => {
                            format!("RAM {:.1}/{:.1} GB", gb(u), gb(t))
                        }
                        _ => "RAM –".into(),
                    };
                    let disk_txt = match (disk_used, disk_total) {
                        (Some(u), Some(t)) if t > 0 => {
                            format!("Disk {:.0}%", u as f64 / t as f64 * 100.0)
                        }
                        _ => "Disk –".into(),
                    };
                    let text = format!("{cpu_txt} · {mem_txt} · {disk_txt}");
                    let row = host_row_poll.clone();
                    glib::idle_add_local_once(move || {
                        row.set_subtitle(&text);
                    });
                }

                // Devices list.
                if let Some(dev_body) = fetch_path(port, "/devices", &token) {
                    if *last_devices.borrow() != dev_body {
                        *last_devices.borrow_mut() = dev_body.clone();
                        for row in devices_rows_poll.borrow_mut().drain(..) {
                            row.unparent();
                        }
                        let devs = json_devices(&dev_body);
                        devices_empty_poll.set_visible(devs.is_empty());
                        for (id, name, addr) in devs {
                            let row = adw::ActionRow::new();
                            row.set_title(&name);
                            row.set_subtitle(&addr);
                            let btn = gtk4::Button::with_label("Disconnect");
                            btn.add_css_class("flat");
                            btn.set_valign(gtk4::Align::Center);
                            let tok_btn = token.clone();
                            btn.connect_clicked(move |_| {
                                let p = port;
                                let t = tok_btn.clone();
                                std::thread::spawn(move || {
                                    http_post(
                                        p,
                                        &format!("/devices/{id}/disconnect?token={t}"),
                                        None,
                                    );
                                });
                            });
                            row.add_suffix(&btn);
                            devices_group_poll.add(&row);
                            devices_rows_poll.borrow_mut().push(row);
                        }
                    }
                }

                // Actions buttons.
                if let Some(act_body) = fetch_path(port, "/actions", &token) {
                    if *last_actions.borrow() != act_body {
                        *last_actions.borrow_mut() = act_body.clone();
                        for btn in action_buttons_poll.borrow_mut().drain(..) {
                            btn.unparent();
                        }
                        let acts = json_actions(&act_body);
                        actions_empty_poll.set_visible(acts.is_empty());
                        for (name, detail) in acts {
                            let btn = gtk4::Button::with_label(&name);
                            btn.set_tooltip_text(Some(&detail));
                            btn.set_valign(gtk4::Align::Center);
                            let tok = token_store_poll.borrow().clone();
                            let name_click = name.clone();
                            btn.connect_clicked(move |_| {
                                let token = tok.clone();
                                let pname = name_click.clone();
                                std::thread::spawn(move || {
                                    let body = format!("{{\"name\":\"{pname}\"}}");
                                    http_post(
                                        port,
                                        &format!("/actions/run?token={token}"),
                                        Some(&body),
                                    );
                                });
                            });
                            actions_group_poll.add(&btn);
                            action_buttons_poll.borrow_mut().push(btn);
                        }
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // ---- Copy token ----
    {
        let token_store_copy = token_store.clone();
        let window_weak = window.downgrade();
        copy.connect_clicked(move |_| {
            let token = token_store_copy.borrow().clone();
            if !token.is_empty() {
                if let Some(win) = window_weak.upgrade() {
                    win.clipboard().set_text(&token);
                }
            }
        });
    }

    // ---- Start / stop ----
    {
        let shared_start = shared.clone();
        let state_row_start = state_row.clone();
        let port_s = port_spin.clone();
        let fps_s = fps_spin.clone();
        let quality_s = quality_spin.clone();
        let width_s = width_spin.clone();
        let token_e = token_entry.clone();
        let toggle_start = toggle.clone();
        let ui_tx_start = ui_tx.clone();

        toggle.connect_clicked(move |_| {
            let is_running = shared_start.child.lock().unwrap().is_some();
            if is_running {
                let child = shared_start.child.lock().unwrap().take();
                if let Some(mut child) = child {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                set_running_ui(false, &toggle_start, &state_row_start);
                let _ = ui_tx_start.send(UiMsg::Log("Server stopped".to_string()));
                return;
            }

            let Some(path) = locate_server() else {
                state_row_start.set_subtitle("error: server binary not found");
                return;
            };

            let mut cmd = Command::new(&path);
            cmd.arg("--port")
                .arg(format!("{}", port_s.value() as u16))
                .arg("--fps")
                .arg(format!("{}", fps_s.value() as i32))
                .arg("--quality")
                .arg(format!("{}", quality_s.value() as i32))
                .arg("--max-width")
                .arg(format!("{}", width_s.value() as i32))
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let custom = token_e.text().trim().to_string();
            if !custom.is_empty() {
                cmd.arg("--token").arg(custom);
            }

            match cmd.spawn() {
                Ok(mut child) => {
                    let stdout = child.stdout.take().expect("stdout piped");
                    let stderr = child.stderr.take().expect("stderr piped");

                    *shared_start.child.lock().unwrap() = Some(child);
                    state_row_start.set_subtitle("Starting…");
                    let _ = ui_tx_start.send(UiMsg::Log(format!("Launched {}", path.display())));
                    let _ = ui_tx_start.send(UiMsg::Spawned);

                    // stdout reader: parse banner lines; detect exit via try_wait.
                    // The Child stays in `shared` so the Stop button can kill it.
                    let tx_out = ui_tx_start.clone();
                    let shared_out = shared_start.clone();
                    std::thread::spawn(move || {
                        let mut lines = BufReader::new(stdout).lines();
                        while let Some(Ok(line)) = lines.next() {
                            let line = line.trim().to_string();
                            if line.is_empty() {
                                continue;
                            }
                            if let Some(rest) = line.strip_prefix("Pairing token") {
                                if let Some(tok) = rest.split(':').nth(1) {
                                    let _ = tx_out.send(UiMsg::Token(tok.trim().to_string()));
                                }
                            } else if line.starts_with("Monitor") {
                                if let Some(idx) = line.find(':') {
                                    let _ = tx_out
                                        .send(UiMsg::Monitor(line[idx + 1..].trim().to_string()));
                                }
                            }
                            if line.contains("===")
                                || line.starts_with("Pairing token")
                                || line.starts_with("Monitor")
                                || line.starts_with("WebSocket")
                            {
                                let _ = tx_out.send(UiMsg::Log(line));
                            }
                        }

                        // stdout hit EOF → poll try_wait until the child exits.
                        // If the Stop button already took the child, just exit.
                        loop {
                            let result = {
                                let mut guard = shared_out.child.lock().unwrap();
                                match guard.as_mut() {
                                    Some(c) => c.try_wait().ok().flatten(),
                                    None => break,
                                }
                            };
                            match result {
                                Some(status) => {
                                    let code = status.code().unwrap_or(-1);
                                    let _ = tx_out.send(UiMsg::Exited(code));
                                    break;
                                }
                                None => std::thread::sleep(Duration::from_millis(100)),
                            }
                        }
                    });

                    // stderr reader (tracing logs).
                    let tx_err = ui_tx_start.clone();
                    std::thread::spawn(move || {
                        let mut lines = BufReader::new(stderr).lines();
                        while let Some(Ok(line)) = lines.next() {
                            let line = line.trim().to_string();
                            if !line.is_empty() {
                                let _ = tx_err.send(UiMsg::Log(line));
                            }
                        }
                    });
                }
                Err(e) => {
                    let _ = ui_tx_start.send(UiMsg::SpawnFailed(e.to_string()));
                }
            }
        });
    }

    // ---- Applications manager window ----
    {
        let window_weak = window.downgrade();
        apps_button.connect_clicked(move |_| {
            if let Some(win) = window_weak.upgrade() {
                build_apps_window(&win);
            }
        });
    }

    window.present();
    window
}

// ===========================================================================
// Applications Manager — installed .desktop apps + native package manager
// ===========================================================================

/// A native package (apt/dnf/pacman/zypper entry).
#[derive(Clone, Debug)]
struct PkgEntry {
    name: String,
    version: String,
    summary: String,
}

/// An upgradable package: installed version -> candidate version.
#[derive(Clone, Debug)]
struct PkgUpdate {
    name: String,
    from: String,
    to: String,
}

/// A systemd service entry.
#[derive(Clone, Debug)]
struct SvcEntry {
    name: String,
    active: bool,
}

/// A .desktop application entry.
#[derive(Clone, Debug)]
struct DeskApp {
    id: String,
    name: String,
    exec: String,
    icon: String,
    group: &'static str,
    path: String,
    removable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PkgMgr {
    Apt,
    Dnf,
    Pacman,
    Zypper,
}

impl PkgMgr {
    fn exe(self) -> &'static str {
        match self {
            PkgMgr::Apt => "apt-get",
            PkgMgr::Dnf => "dnf",
            PkgMgr::Pacman => "pacman",
            PkgMgr::Zypper => "zypper",
        }
    }

    fn label(self) -> &'static str {
        match self {
            PkgMgr::Apt => "APT",
            PkgMgr::Dnf => "DNF",
            PkgMgr::Pacman => "Pacman",
            PkgMgr::Zypper => "Zypper",
        }
    }
}

fn which(exe: &str) -> Option<PathBuf> {
    let path_env = std::env::var("PATH").ok()?;
    path_env
        .split(':')
        .map(|d| PathBuf::from(d).join(exe))
        .find(|p| is_executable(p))
}

/// Detect the distro package manager. rpm-based distros are tried after apt.
fn detect_pkg_mgr() -> Option<PkgMgr> {
    for (mgr, probe) in [
        (PkgMgr::Apt, "apt-get"),
        (PkgMgr::Dnf, "dnf"),
        (PkgMgr::Pacman, "pacman"),
        (PkgMgr::Zypper, "zypper"),
    ] {
        if which(probe).is_some() {
            return Some(mgr);
        }
    }
    None
}

/// `pkexec` is used for mutating commands when present (polkit prompt);
/// otherwise the command runs directly and may fail on permissions.
fn have_pkexec() -> bool {
    which("pkexec").is_some()
}

fn run_cmd(exe: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("{exe}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("{exe} exited with {}", out.status)
        } else {
            stderr
        })
    }
}

/// Mutating package commands need root; wrap in pkexec when available.
fn run_mut(mgr: PkgMgr, args: &[&str]) -> Result<String, String> {
    if have_pkexec() {
        let mut full: Vec<String> = vec![mgr.exe().to_string()];
        full.extend(args.iter().map(|s| s.to_string()));
        let arg_refs: Vec<&str> = full.iter().map(String::as_str).collect();
        run_cmd("pkexec", &arg_refs)
    } else {
        run_cmd(mgr.exe(), args)
    }
}

// ---- rpm helpers (dnf/zypper share the rpm database) ----

fn rpm_installed() -> Vec<PkgEntry> {
    run_cmd("rpm", &["-qa", "--qf", "%{NAME}\t%{VERSION}-%{RELEASE}\n"])
        .map(|out| {
            out.lines()
                .filter_map(|l| {
                    let mut it = l.splitn(2, '\t');
                    Some(PkgEntry {
                        name: it.next()?.to_string(),
                        version: it.next().unwrap_or("").to_string(),
                        summary: String::new(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn strip_arch(token: &str) -> String {
    for arch in [".x86_64", ".noarch", ".aarch64", ".i686", ".src"] {
        if let Some(stripped) = token.strip_suffix(arch) {
            return stripped.to_string();
        }
    }
    token.to_string()
}

// ---- per-manager implementations ----

impl PkgMgr {
    fn version(self) -> String {
        let exe = match self {
            PkgMgr::Pacman => "pacman",
            other => other.exe(),
        };
        run_cmd(exe, &["--version"])
            .ok()
            .and_then(|o| o.lines().next().map(str::to_string))
            .unwrap_or_else(|| self.label().to_string())
    }

    fn installed(self) -> Vec<PkgEntry> {
        match self {
            PkgMgr::Apt => run_cmd(
                "dpkg-query",
                &["-W", "-f=${db:Status-Abbrev}\t${Package}\t${Version}\n"],
            )
            .map(|out| {
                out.lines()
                    .filter(|l| l.starts_with("ii "))
                    .filter_map(|l| {
                        let mut it = l.splitn(3, '\t');
                        it.next()?;
                        let raw = it.next()?;
                        let name = raw.rsplit_once(':').map(|(n, _)| n).unwrap_or(raw);
                        Some(PkgEntry {
                            name: name.to_string(),
                            version: it.next().unwrap_or("").to_string(),
                            summary: String::new(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
            PkgMgr::Dnf | PkgMgr::Zypper => rpm_installed(),
            PkgMgr::Pacman => run_cmd("pacman", &["-Q"])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let mut it = l.splitn(2, ' ');
                            Some(PkgEntry {
                                name: it.next()?.to_string(),
                                version: it.next().unwrap_or("").to_string(),
                                summary: String::new(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn search(self, query: &str) -> Vec<PkgEntry> {
        match self {
            PkgMgr::Apt => run_cmd("apt-cache", &["search", "--names-only", query])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let (name, desc) = l.split_once(" - ").unwrap_or((l, ""));
                            Some(PkgEntry {
                                name: name.trim().to_string(),
                                version: String::new(),
                                summary: desc.trim().to_string(),
                            })
                        })
                        .filter(|p| !p.name.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            PkgMgr::Dnf => run_cmd("dnf", &["-q", "search", query])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if l.is_empty() || l.starts_with('=') || l.starts_with("Available") {
                                return None;
                            }
                            let (head, desc) = l.split_once(" : ").unwrap_or((l, ""));
                            let token = head.split_whitespace().next()?;
                            Some(PkgEntry {
                                name: strip_arch(token),
                                version: String::new(),
                                summary: desc.trim().to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            PkgMgr::Pacman => run_cmd("pacman", &["-Ss", query])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if !l.contains('/') {
                                return None;
                            }
                            let rest = l.split_once('/')?.1;
                            let mut it = rest.splitn(3, ' ');
                            let name = it.next()?;
                            let version = it.next().unwrap_or("");
                            let desc = it.next().unwrap_or("").trim().to_string();
                            Some(PkgEntry {
                                name: name.to_string(),
                                version: version.to_string(),
                                summary: desc,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            PkgMgr::Zypper => run_cmd("zypper", &["-q", "search", query])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if l.is_empty() {
                                return None;
                            }
                            let mut it = l.split_whitespace();
                            let name = strip_arch(it.next()?);
                            let summary = it.collect::<Vec<_>>().join(" ");
                            Some(PkgEntry {
                                name,
                                version: String::new(),
                                summary,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn outdated(self) -> Vec<PkgUpdate> {
        match self {
            PkgMgr::Apt => run_cmd("apt", &["list", "--upgradable"])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if l.starts_with("Listing") || !l.contains('/') {
                                return None;
                            }
                            let (name, rest) = l.split_once('/')?;
                            let to = rest.split_whitespace().nth(1)?.to_string();
                            let from = rest
                                .split("upgradable from:")
                                .nth(1)
                                .and_then(|s| s.trim_end_matches(']').split(',').next())
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            Some(PkgUpdate {
                                name: name.to_string(),
                                from,
                                to,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            PkgMgr::Dnf => run_cmd("dnf", &["-q", "check-update"])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if l.is_empty()
                                || l.starts_with("Last metadata")
                                || l.contains("security")
                            {
                                return None;
                            }
                            let mut it = l.split_whitespace();
                            let name = strip_arch(it.next()?);
                            let to = it.next().unwrap_or("—").to_string();
                            Some(PkgUpdate {
                                name,
                                from: String::new(),
                                to,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            PkgMgr::Pacman => which("checkupdates")
                .and_then(|p| {
                    Command::new(p)
                        .output()
                        .ok()
                        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                })
                .or_else(|| run_cmd("pacman", &["-Qu"]).ok())
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if l.is_empty() {
                                return None;
                            }
                            let (name, vers) = l.split_once(' ')?;
                            let (from, to) = vers
                                .split_once(" -> ")
                                .map(|(a, b)| (a.to_string(), b.to_string()))
                                .unwrap_or_else(|| (String::new(), vers.to_string()));
                            Some(PkgUpdate {
                                name: name.to_string(),
                                from,
                                to,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            PkgMgr::Zypper => run_cmd("zypper", &["-q", "list-updates"])
                .map(|out| {
                    out.lines()
                        .filter_map(|l| {
                            let l = l.trim();
                            if l.is_empty() || l.starts_with("Loading") || l.contains("repository")
                            {
                                return None;
                            }
                            let mut it = l.split_whitespace();
                            let name = strip_arch(it.next()?);
                            let mut from = String::new();
                            let mut to = String::new();
                            for tok in it {
                                if let Some(v) = tok.strip_prefix('v') {
                                    if from.is_empty() {
                                        from = v.to_string();
                                    } else {
                                        to = v.to_string();
                                    }
                                }
                            }
                            Some(PkgUpdate { name, from, to })
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn install(self, name: &str) -> Result<String, String> {
        match self {
            PkgMgr::Apt => run_mut(self, &["install", "-y", name]),
            PkgMgr::Dnf => run_mut(self, &["install", "-y", name]),
            PkgMgr::Pacman => run_mut(self, &["-S", "--noconfirm", name]),
            PkgMgr::Zypper => run_mut(self, &["--non-interactive", "install", name]),
        }
    }

    fn remove(self, name: &str) -> Result<String, String> {
        match self {
            PkgMgr::Apt => run_mut(self, &["remove", "-y", name]),
            PkgMgr::Dnf => run_mut(self, &["remove", "-y", name]),
            PkgMgr::Pacman => run_mut(self, &["-Rs", "--noconfirm", name]),
            PkgMgr::Zypper => run_mut(self, &["--non-interactive", "remove", name]),
        }
    }

    fn upgrade(self, name: &str) -> Result<String, String> {
        match self {
            PkgMgr::Apt => run_mut(self, &["install", "--only-upgrade", "-y", name]),
            PkgMgr::Dnf | PkgMgr::Zypper => run_mut(self, &["update", "-y", name]),
            PkgMgr::Pacman => run_mut(self, &["-S", "--noconfirm", name]),
        }
    }

    fn upgrade_all(self) -> Result<String, String> {
        match self {
            PkgMgr::Apt => run_mut(self, &["upgrade", "-y"]),
            PkgMgr::Dnf | PkgMgr::Zypper => run_mut(self, &["update", "-y"]),
            PkgMgr::Pacman => run_mut(self, &["-Su", "--noconfirm"]),
        }
    }

    fn update_metadata(self) -> Result<String, String> {
        match self {
            PkgMgr::Apt => run_mut(self, &["update"]),
            PkgMgr::Dnf => run_mut(self, &["makecache"]),
            PkgMgr::Pacman => run_mut(self, &["-Sy"]),
            PkgMgr::Zypper => run_mut(self, &["--non-interactive", "refresh"]),
        }
    }
}

/// systemd services: enabled unit files + live active state.
fn systemd_services() -> Vec<SvcEntry> {
    let units = run_cmd(
        "systemctl",
        &[
            "list-unit-files",
            "--type=service",
            "--state=enabled",
            "--no-legend",
            "--no-pager",
        ],
    )
    .unwrap_or_default();
    let names: Vec<String> = units
        .lines()
        .filter_map(|l| l.split_whitespace().next().map(str::to_string))
        .filter(|n| n.ends_with(".service"))
        .collect();
    if names.is_empty() {
        return Vec::new();
    }
    let args: Vec<&str> = names.iter().map(String::as_str).collect();
    let states = run_cmd("systemctl", &{
        let mut v = vec!["is-active"];
        v.extend(args.iter().copied());
        v
    })
    .unwrap_or_default();
    // is-active prints one line per unit in order; align by index.
    let state_lines: Vec<&str> = states.lines().collect();
    names
        .into_iter()
        .enumerate()
        .map(|(i, name)| SvcEntry {
            active: state_lines
                .get(i)
                .map(|s| s.trim() == "active")
                .unwrap_or(false),
            name,
        })
        .collect()
}

// systemctl doesn't need a package manager; keep it separate from PkgMgr.
fn svc_action(action: &str, name: &str) -> Result<String, String> {
    if have_pkexec() {
        run_cmd("pkexec", &["systemctl", action, name])
    } else {
        run_cmd("systemctl", &[action, name])
    }
}

// ---- .desktop applications ----

fn desktop_app_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        dirs.push(home.join(".local/share/applications"));
        dirs.push(home.join(".local/share/flatpak/exports/share/applications"));
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    dirs
}

fn map_desktop_group(categories: &[String]) -> &'static str {
    for cat in categories {
        let c = cat.to_lowercase();
        if c.contains("game") {
            return "Games";
        }
        if c.contains("office") {
            return "Office";
        }
        if c.contains("development") || c.contains("ide") {
            return "Development";
        }
        if c.contains("graphics") || c.contains("photography") {
            return "Graphics";
        }
        if c.contains("network") || c.contains("web") || c.contains("email") {
            return "Internet";
        }
        if c.contains("audio") || c.contains("video") || c.contains("player") {
            return "Audio & Video";
        }
        if c.contains("science") || c.contains("education") {
            return "Education";
        }
    }
    "Utility"
}

fn parse_desktop_file(path: &std::path::Path) -> Option<DeskApp> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut name = String::new();
    let mut exec = String::new();
    let mut icon = String::new();
    let mut categories: Vec<String> = Vec::new();
    let mut is_app = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().to_string();
        match key {
            "Type" => is_app = value == "Application",
            "NoDisplay" | "Hidden" => {
                if value == "true" {
                    return None;
                }
            }
            "Name" => {
                if name.is_empty() {
                    name = value;
                }
            }
            "Exec" => exec = value,
            "Icon" => icon = value,
            "Categories" => {
                categories = value
                    .split(';')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            _ => {}
        }
    }

    if !is_app || name.is_empty() || exec.is_empty() {
        return None;
    }

    let user_dir = std::env::var("HOME")
        .map(|h| PathBuf::from(h).join(".local/share/applications"))
        .ok();
    let removable = user_dir.map(|d| path.starts_with(d)).unwrap_or(false);

    Some(DeskApp {
        id: path.file_stem()?.to_string_lossy().to_string(),
        name,
        exec,
        icon,
        group: map_desktop_group(&categories),
        path: path.display().to_string(),
        removable,
    })
}

fn scan_desktop_apps() -> Vec<DeskApp> {
    let mut seen = std::collections::HashSet::new();
    let mut apps = Vec::new();
    for dir in desktop_app_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(app) = parse_desktop_file(&path) else {
                continue;
            };
            if seen.insert(app.id.clone()) {
                apps.push(app);
            }
        }
    }
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

/// Split an Exec line into program + args, dropping field codes and env
/// assignments. Good enough for launching; not a full shell parser.
fn parse_exec(exec: &str) -> Option<(String, Vec<String>)> {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut has_token = false;
    for c in exec.chars() {
        match c {
            '"' => {
                in_quote = !in_quote;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quote => {
                if has_token || !cur.is_empty() {
                    parts.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            _ => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token || !cur.is_empty() {
        parts.push(cur);
    }
    while parts
        .first()
        .is_some_and(|t| t.contains('=') && !t.contains('/'))
    {
        parts.remove(0);
    }
    let program = parts.first()?.clone();
    let args: Vec<String> = parts
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with('%'))
        .cloned()
        .collect();
    Some((program, args))
}

fn launch_desktop_app(app: &DeskApp) {
    if let Some((program, args)) = parse_exec(&app.exec) {
        let _ = Command::new(program).args(args).spawn();
    }
}

// ---- manager window messages ----

#[derive(Debug)]
enum AppsMsg {
    Apps(Vec<DeskApp>),
    Installed(Vec<PkgEntry>),
    Updates(Vec<PkgUpdate>),
    Services(Vec<SvcEntry>),
    SearchResults(Vec<PkgEntry>),
    Status(String),
}

fn pkg_row(entry: &PkgEntry, subtitle_extra: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(&entry.name);
    let mut sub = entry.summary.clone();
    if !entry.version.is_empty() {
        if !sub.is_empty() {
            sub.push_str(" · ");
        }
        sub.push_str(&entry.version);
    }
    if !subtitle_extra.is_empty() {
        if !sub.is_empty() {
            sub.push_str(" · ");
        }
        sub.push_str(subtitle_extra);
    }
    row.set_subtitle(if sub.is_empty() { " " } else { &sub });
    row
}

fn clear_box(widget: &gtk4::Widget) {
    while let Some(child) = widget.first_child() {
        child.unparent();
    }
}

/// ListBox children must be rows; wrap a label in a plain ListBoxRow.
fn label_row(text: &str, xalign: f32, css: &str) -> gtk4::ListBoxRow {
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(xalign);
    if !css.is_empty() {
        label.add_css_class(css);
    }
    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&label));
    row.set_selectable(false);
    row
}

/// Rebuilds the apps list inside `list_box`, grouped by category.
fn rebuild_apps_list(
    list_box: &gtk4::ListBox,
    apps: &[DeskApp],
    on_open: &Rc<dyn Fn(&DeskApp)>,
    on_remove: &Rc<dyn Fn(&DeskApp)>,
) {
    clear_box(list_box.upcast_ref());
    let mut last_group: Option<&str> = None;
    for app in apps {
        if last_group != Some(app.group) {
            let header = label_row(app.group, 0.0, "dim-label");
            header.set_margin_top(10);
            header.set_margin_bottom(4);
            list_box.append(&header);
            last_group = Some(app.group);
        }
        let row = pkg_row(
            &PkgEntry {
                name: app.name.clone(),
                version: String::new(),
                summary: String::new(),
            },
            "",
        );
        let open_btn = gtk4::Button::with_label("Open");
        open_btn.add_css_class("flat");
        open_btn.set_valign(gtk4::Align::Center);
        {
            let app = app.clone();
            let f = on_open.clone();
            open_btn.connect_clicked(move |_| f(&app));
        }
        row.add_suffix(&open_btn);
        if app.removable {
            let rm_btn = gtk4::Button::with_label("Remove");
            rm_btn.add_css_class("flat");
            rm_btn.add_css_class("destructive-action");
            rm_btn.set_valign(gtk4::Align::Center);
            {
                let app = app.clone();
                let f = on_remove.clone();
                rm_btn.connect_clicked(move |_| f(&app));
            }
            row.add_suffix(&rm_btn);
        }
        list_box.append(&row);
    }
    if apps.is_empty() {
        list_box.append(&label_row("No applications found.", 0.5, "dim-label"));
    }
}

fn rebuild_pkg_list(
    list_box: &gtk4::ListBox,
    entries: &[PkgEntry],
    subtitle_extra: impl Fn(&PkgEntry) -> String,
    on_install: Option<&Rc<dyn Fn(String)>>,
    on_remove: Option<&Rc<dyn Fn(String)>>,
) {
    clear_box(list_box.upcast_ref());
    for entry in entries {
        let row = pkg_row(entry, &subtitle_extra(entry));
        if let Some(f) = on_install {
            let btn = gtk4::Button::with_label("Install");
            btn.add_css_class("flat");
            btn.set_valign(gtk4::Align::Center);
            {
                let name = entry.name.clone();
                let f = f.clone();
                btn.connect_clicked(move |_| f(name.clone()));
            }
            row.add_suffix(&btn);
        }
        if let Some(f) = on_remove {
            let btn = gtk4::Button::with_label("Remove");
            btn.add_css_class("flat");
            btn.add_css_class("destructive-action");
            btn.set_valign(gtk4::Align::Center);
            {
                let name = entry.name.clone();
                let f = f.clone();
                btn.connect_clicked(move |_| f(name.clone()));
            }
            row.add_suffix(&btn);
        }
        list_box.append(&row);
    }
    if entries.is_empty() {
        list_box.append(&label_row("Nothing here.", 0.5, "dim-label"));
    }
}

fn rebuild_updates_list(
    list_box: &gtk4::ListBox,
    updates: &[PkgUpdate],
    on_upgrade: &Rc<dyn Fn(String)>,
) {
    clear_box(list_box.upcast_ref());
    for u in updates {
        let row = adw::ActionRow::new();
        row.set_title(&u.name);
        let sub = if u.from.is_empty() {
            format!("→ {}", u.to)
        } else {
            format!("{} → {}", u.from, u.to)
        };
        row.set_subtitle(&sub);
        let btn = gtk4::Button::with_label("Upgrade");
        btn.add_css_class("flat");
        btn.set_valign(gtk4::Align::Center);
        {
            let name = u.name.clone();
            let f = on_upgrade.clone();
            btn.connect_clicked(move |_| f(name.clone()));
        }
        row.add_suffix(&btn);
        list_box.append(&row);
    }
    if updates.is_empty() {
        list_box.append(&label_row("All packages are up to date.", 0.5, "dim-label"));
    }
}

fn rebuild_services_list(
    list_box: &gtk4::ListBox,
    services: &[SvcEntry],
    on_action: &Rc<dyn Fn(&str, &str)>,
) {
    clear_box(list_box.upcast_ref());
    for svc in services {
        let row = adw::ActionRow::new();
        row.set_title(svc.name.trim_end_matches(".service"));
        row.set_subtitle(if svc.active { "active" } else { "inactive" });
        let names = ["start", "stop", "restart"];
        for action in names {
            if action == "stop" && !svc.active {
                continue;
            }
            if action != "stop" && svc.active && action == "start" {
                continue;
            }
            let btn = gtk4::Button::with_label(match action {
                "start" => "Start",
                "stop" => "Stop",
                _ => "Restart",
            });
            btn.add_css_class("flat");
            btn.set_valign(gtk4::Align::Center);
            {
                let name = svc.name.clone();
                let f = on_action.clone();
                let a = action.to_string();
                btn.connect_clicked(move |_| f(&a, &name));
            }
            row.add_suffix(&btn);
        }
        list_box.append(&row);
    }
    if services.is_empty() {
        list_box.append(&label_row("No enabled services.", 0.5, "dim-label"));
    }
}

fn build_apps_window(parent: &adw::Window) {
    let window = adw::Window::new();
    window.set_title(Some("Applications"));
    window.set_default_size(720, 640);
    window.set_transient_for(Some(parent));

    let mgr = detect_pkg_mgr();

    let header = gtk4::HeaderBar::new();
    let title = adw::WindowTitle::new("Applications", "Apps & packages");
    header.set_title_widget(Some(&title));
    let refresh_btn = gtk4::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some("Refresh"));
    header.pack_end(&refresh_btn);
    window.set_titlebar(Some(&header));

    let (tx, rx) = std::sync::mpsc::channel::<AppsMsg>();

    // ---- page: installed desktop apps ----
    let apps_search = gtk4::SearchEntry::new();
    apps_search.set_placeholder_text(Some("Search apps"));

    let apps_list = gtk4::ListBox::new();
    let apps_scroll = gtk4::ScrolledWindow::new();
    apps_scroll.set_child(Some(&apps_list));
    apps_scroll.set_vexpand(true);

    let apps_page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    apps_page.append(&apps_search);
    apps_page.append(&apps_scroll);

    // ---- page: package search ----
    let pkg_search = gtk4::SearchEntry::new();
    pkg_search.set_placeholder_text(Some("Search packages"));

    let pkg_list = gtk4::ListBox::new();
    let pkg_scroll = gtk4::ScrolledWindow::new();
    pkg_scroll.set_child(Some(&pkg_list));
    pkg_scroll.set_vexpand(true);

    let pkg_page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    pkg_page.append(&pkg_search);
    pkg_page.append(&pkg_scroll);

    // ---- page: installed packages ----
    let installed_list = gtk4::ListBox::new();
    let installed_scroll = gtk4::ScrolledWindow::new();
    installed_scroll.set_child(Some(&installed_list));
    installed_scroll.set_vexpand(true);

    let installed_filter = gtk4::SearchEntry::new();
    installed_filter.set_placeholder_text(Some("Filter installed"));
    let installed_page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    installed_page.append(&installed_filter);
    installed_page.append(&installed_scroll);

    // ---- page: updates ----
    let updates_list = gtk4::ListBox::new();
    let updates_scroll = gtk4::ScrolledWindow::new();
    updates_scroll.set_child(Some(&updates_list));
    updates_scroll.set_vexpand(true);
    let updates_page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    updates_page.append(&updates_scroll);

    // ---- page: services ----
    let services_list = gtk4::ListBox::new();
    let services_scroll = gtk4::ScrolledWindow::new();
    services_scroll.set_child(Some(&services_list));
    services_scroll.set_vexpand(true);
    let services_page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    services_page.append(&services_scroll);

    let stack = adw::ViewStack::new();
    stack.add_named(&apps_page, Some("apps"));
    stack.add_named(&pkg_page, Some("packages"));
    stack.add_named(&installed_page, Some("installed"));
    stack.add_named(&updates_page, Some("updates"));
    stack.add_named(&services_page, Some("services"));
    stack.set_visible_child_name("apps");

    let switcher = adw::ViewSwitcher::new();
    switcher.set_stack(Some(&stack));

    let switcher_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    switcher_box.append(&switcher);

    let status_label = gtk4::Label::new(Some(""));
    status_label.set_xalign(0.0);
    status_label.add_css_class("dim-label");
    status_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    status_label.set_margin_start(12);
    status_label.set_margin_end(12);
    status_label.set_margin_bottom(6);

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    body.append(&switcher_box);
    body.append(&stack);
    body.append(&status_label);

    let clamp = adw::Clamp::new();
    clamp.set_child(Some(&body));
    clamp.set_maximum_size(900);
    clamp.set_tightening_threshold(680);

    window.set_content(Some(&clamp));

    // ---- shared state for callbacks ----
    let apps_data: Rc<std::cell::RefCell<Vec<DeskApp>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    let installed_data: Rc<std::cell::RefCell<Vec<PkgEntry>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    let updates_data: Rc<std::cell::RefCell<Vec<PkgUpdate>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    let services_data: Rc<std::cell::RefCell<Vec<SvcEntry>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));

    // Launch / remove app callbacks (main thread).
    let on_open: Rc<dyn Fn(&DeskApp)> = { Rc::new(|app| launch_desktop_app(app)) };
    let on_remove_app: Rc<dyn Fn(&DeskApp)> = {
        let tx_r = tx.clone();
        let apps_data_r = apps_data.clone();
        Rc::new(move |app| match std::fs::remove_file(&app.path) {
            Ok(()) => {
                apps_data_r.borrow_mut().retain(|a| a.id != app.id);
                let _ = tx_r.send(AppsMsg::Status(format!("Removed {}", app.name)));
                let _ = tx_r.send(AppsMsg::Apps(apps_data_r.borrow().clone()));
            }
            Err(e) => {
                let _ = tx_r.send(AppsMsg::Status(format!("Remove failed: {e}")));
            }
        })
    };

    // Package mutation callbacks: run on a worker, then reload everything.
    let make_mutation = |verb: &'static str| -> Rc<dyn Fn(String)> {
        let tx_m = tx.clone();
        Rc::new(move |name: String| {
            let tx_w = tx_m.clone();
            let Some(m) = mgr else { return };
            std::thread::spawn(move || {
                let _ = tx_w.send(AppsMsg::Status(format!("{verb} {name}…")));
                let res = match verb {
                    "Install" => m.install(&name),
                    "Remove" => m.remove(&name),
                    "Upgrade" => m.upgrade(&name),
                    _ => Err("unknown".to_string()),
                };
                match res {
                    Ok(_) => {
                        let _ = tx_w.send(AppsMsg::Status(format!("{verb} {name} done")));
                        reload_packages(&tx_w, m);
                    }
                    Err(e) => {
                        let _ = tx_w.send(AppsMsg::Status(format!("{verb} failed: {e}")));
                    }
                }
            });
        })
    };
    let on_remove_pkg = make_mutation("Remove");
    let on_upgrade_pkg = make_mutation("Upgrade");

    let on_install_pkg: Rc<dyn Fn(String)> = {
        let tx_i = tx.clone();
        Rc::new(move |name: String| {
            let tx_w = tx_i.clone();
            let Some(m) = mgr else { return };
            std::thread::spawn(move || {
                let _ = tx_w.send(AppsMsg::Status(format!("Install {name}…")));
                match m.install(&name) {
                    Ok(_) => {
                        let _ = tx_w.send(AppsMsg::Status(format!("Install {name} done")));
                        reload_packages(&tx_w, m);
                    }
                    Err(e) => {
                        let _ = tx_w.send(AppsMsg::Status(format!("Install failed: {e}")));
                    }
                }
            });
        })
    };

    // Search callback.
    {
        let tx_s = tx.clone();
        pkg_search.connect_activate(move |entry| {
            let query = entry.text().trim().to_string();
            if query.is_empty() {
                return;
            }
            let tx_w = tx_s.clone();
            let Some(m) = mgr else {
                let _ = tx_w.send(AppsMsg::Status("No package manager found".to_string()));
                return;
            };
            std::thread::spawn(move || {
                let results = m.search(&query);
                let _ = tx_w.send(AppsMsg::SearchResults(results));
            });
        });
    }

    // Installed filter.
    let on_remove_pkg_f = on_remove_pkg.clone();
    {
        let installed_data_f = installed_data.clone();
        let installed_list_f = installed_list.clone();
        installed_filter.connect_search_changed(move |entry| {
            let q = entry.text().to_lowercase();
            let filtered: Vec<PkgEntry> = installed_data_f
                .borrow()
                .iter()
                .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q))
                .cloned()
                .collect();
            rebuild_pkg_list(
                &installed_list_f,
                &filtered,
                |e| e.version.clone(),
                None,
                Some(&on_remove_pkg_f),
            );
        });
    }

    // Apps search filter.
    let on_open_s = on_open.clone();
    let on_remove_app_s = on_remove_app.clone();
    {
        let apps_data_s = apps_data.clone();
        let apps_list_s = apps_list.clone();
        apps_search.connect_search_changed(move |entry| {
            let q = entry.text().to_lowercase();
            let filtered: Vec<DeskApp> = apps_data_s
                .borrow()
                .iter()
                .filter(|a| {
                    q.is_empty()
                        || a.name.to_lowercase().contains(&q)
                        || a.group.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();
            rebuild_apps_list(&apps_list_s, &filtered, &on_open_s, &on_remove_app_s);
        });
    }

    // Services action callback.
    let on_svc_action: Rc<dyn Fn(&str, &str)> = {
        let tx_v = tx.clone();
        Rc::new(move |action: &str, name: &str| {
            let tx_w = tx_v.clone();
            let name = name.to_string();
            let action = action.to_string();
            std::thread::spawn(move || {
                let _ = tx_w.send(AppsMsg::Status(format!("{action} {name}…")));
                match svc_action(&action, &name) {
                    Ok(_) => {
                        let _ = tx_w.send(AppsMsg::Status(format!("{action} {name} done")));
                        let svcs = systemd_services();
                        let _ = tx_w.send(AppsMsg::Services(svcs));
                    }
                    Err(e) => {
                        let _ = tx_w.send(AppsMsg::Status(format!("{action} failed: {e}")));
                    }
                }
            });
        })
    };

    // Upgrade-all button on the updates page header row.
    {
        let upgrade_all_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        upgrade_all_row.set_halign(gtk4::Align::End);
        upgrade_all_row.set_margin_top(6);
        upgrade_all_row.set_margin_end(12);
        let all_btn = gtk4::Button::with_label("Upgrade all");
        all_btn.add_css_class("suggested-action");
        {
            let tx_a = tx.clone();
            all_btn.connect_clicked(move |_| {
                let tx_w = tx_a.clone();
                let Some(m) = mgr else { return };
                std::thread::spawn(move || {
                    let _ = tx_w.send(AppsMsg::Status("Upgrade all…".to_string()));
                    match m.upgrade_all() {
                        Ok(_) => {
                            let _ = tx_w.send(AppsMsg::Status("Upgrade all done".to_string()));
                            reload_packages(&tx_w, m);
                        }
                        Err(e) => {
                            let _ = tx_w.send(AppsMsg::Status(format!("Upgrade all failed: {e}")));
                        }
                    }
                });
            });
        }
        upgrade_all_row.append(&all_btn);
        updates_page.prepend(&upgrade_all_row);
    }

    // Refresh button + initial load.
    {
        let tx_r = tx.clone();
        let apps_data_r = apps_data.clone();
        refresh_btn.connect_clicked(move |_| {
            let _ = tx_r.send(AppsMsg::Status("Refreshing…".to_string()));
            let apps = scan_desktop_apps();
            apps_data_r.replace(apps.clone());
            let _ = tx_r.send(AppsMsg::Apps(apps));
            if let Some(m) = mgr {
                reload_packages(&tx_r, m);
            }
            let svcs = systemd_services();
            let _ = tx_r.send(AppsMsg::Services(svcs));
        });
    }

    // ---- message pump ----
    {
        let apps_list_m = apps_list.clone();
        let pkg_list_m = pkg_list.clone();
        let installed_list_m = installed_list.clone();
        let updates_list_m = updates_list.clone();
        let services_list_m = services_list.clone();
        let status_m = status_label.clone();
        let apps_data_m = apps_data.clone();
        let installed_data_m = installed_data.clone();
        let updates_data_m = updates_data.clone();
        let services_data_m = services_data.clone();
        glib::timeout_add_local(Duration::from_millis(50), move || {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    AppsMsg::Apps(apps) => {
                        apps_data_m.replace(apps.clone());
                        rebuild_apps_list(&apps_list_m, &apps, &on_open, &on_remove_app);
                    }
                    AppsMsg::Installed(entries) => {
                        installed_data_m.replace(entries.clone());
                        rebuild_pkg_list(
                            &installed_list_m,
                            &entries,
                            |e| e.version.clone(),
                            None,
                            Some(&on_remove_pkg),
                        );
                    }
                    AppsMsg::Updates(updates) => {
                        updates_data_m.replace(updates.clone());
                        rebuild_updates_list(&updates_list_m, &updates, &on_upgrade_pkg);
                    }
                    AppsMsg::Services(svcs) => {
                        services_data_m.replace(svcs.clone());
                        rebuild_services_list(&services_list_m, &svcs, &on_svc_action);
                    }
                    AppsMsg::SearchResults(results) => {
                        rebuild_pkg_list(
                            &pkg_list_m,
                            &results,
                            |e| e.summary.clone(),
                            Some(&on_install_pkg),
                            None,
                        );
                    }
                    AppsMsg::Status(text) => {
                        status_m.set_text(&text);
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // Initial load.
    {
        let tx_i = tx.clone();
        std::thread::spawn(move || {
            let apps = scan_desktop_apps();
            let _ = tx_i.send(AppsMsg::Apps(apps));
            if let Some(m) = mgr {
                let ver = m.version();
                let _ = tx_i.send(AppsMsg::Status(format!("Package manager: {ver}")));
                reload_packages(&tx_i, m);
            } else {
                let _ = tx_i.send(AppsMsg::Status(
                    "No package manager found (apt/dnf/pacman/zypper)".to_string(),
                ));
            }
            let svcs = systemd_services();
            let _ = tx_i.send(AppsMsg::Services(svcs));
        });
    }

    window.present();
}

/// Runs every package read on one worker thread and posts the results.
fn reload_packages(tx: &std::sync::mpsc::Sender<AppsMsg>, mgr: PkgMgr) {
    let installed = mgr.installed();
    let _ = tx.send(AppsMsg::Installed(installed));
    let updates = mgr.outdated();
    let _ = tx.send(AppsMsg::Updates(updates));
}

fn main() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("io.github.hieudoanm.open.deck.linux")
        .build();
    app.connect_activate(|app| {
        build_ui(app);
    });
    app.run()
}
