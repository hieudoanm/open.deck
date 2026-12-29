use std::io::Read;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc as std_mpsc};
use std::thread;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use image::ImageFormat;
use qrcode::QrCode;
use rune::Pixels;
use serde::de::DeserializeOwned;
use serde_json::json;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::state::{Screen, State};
use crate::types::{
    ActionInfo, AppEntry, ClipboardEntry, ControlsResponse, DeviceInfo, DnsResult, IpResponse,
    PortEntry, ServerEvent, StatusMsg, WorkspacesResponse,
};

fn encoded_token(token: &str) -> String {
    url::form_urlencoded::byte_serialize(token.as_bytes()).collect()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .new_agent()
}

fn read_body(mut response: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    response
        .body_mut()
        .as_reader()
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn get_json<T: DeserializeOwned>(base: &str, path: &str, token: &str) -> Result<T, String> {
    let sep = if path.contains('?') { '&' } else { '?' };
    let url = format!("{base}{path}{sep}token={}", encoded_token(token));
    let response = agent().get(&url).call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let bytes = read_body(response)?;
    if status != 200 {
        return Err(format!("{path}: HTTP {status}"));
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))
}

fn send_json(
    base: &str,
    method: &str,
    path: &str,
    token: &str,
    body: Option<serde_json::Value>,
) -> Result<String, String> {
    let url = format!("{base}{path}?token={}", encoded_token(token));
    let agent = agent();
    let body_text = body.map(|v| v.to_string()).unwrap_or_default();
    let response = match method {
        "POST" => agent
            .post(&url)
            .header("content-type", "application/json")
            .send(body_text.as_bytes())
            .map_err(|e| e.to_string())?,
        "DELETE" => agent.delete(&url).call().map_err(|e| e.to_string())?,
        _ => return Err(format!("unsupported method {method}")),
    };
    let status = response.status().as_u16();
    let bytes = read_body(response)?;
    let text = String::from_utf8_lossy(&bytes).trim().to_string();
    if !(200..300).contains(&status) {
        return Err(if text.is_empty() {
            format!("HTTP {status}")
        } else {
            text
        });
    }
    Ok(if text.is_empty() { "ok".into() } else { text })
}

pub fn apply_pairing_link(s: &mut State) {
    let text = s.pairing_link.text.trim().to_string();
    if text.is_empty() {
        return;
    }
    let Ok(url) = url::Url::parse(&text) else {
        s.link_message.clear();
        return;
    };
    let get = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let mut host = None;
    let mut port = None;
    let mut token = get("token");
    match url.scheme() {
        "opendeck" if url.host_str() == Some("connect") => {
            host = get("host");
            port = get("port");
        }
        "http" | "https" => {
            host = get("host").or_else(|| url.host_str().map(str::to_string));
            port = get("port").or_else(|| url.port().map(|p| p.to_string()));
        }
        "ws" | "wss" => {
            host = url.host_str().map(str::to_string);
            port = url.port().map(|p| p.to_string());
        }
        _ => {}
    }
    if host.is_none() && token.is_none() {
        s.link_message.clear();
        return;
    }
    if let Some(host) = host {
        s.host.text = host;
    }
    if let Some(port) = port {
        s.port.text = port;
    }
    if let Some(value) = token.take() {
        s.token.text = value;
    }
    s.link_message = "Pairing details filled — press Connect".into();
}

fn lan_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("192.0.2.1:80")?;
            socket.local_addr()
        })
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

fn qr_pixels(payload: &str) -> Result<Pixels, String> {
    let code = QrCode::new(payload.as_bytes()).map_err(|e| e.to_string())?;
    let modules = code.width();
    let quiet = 4usize;
    let scale = 7usize;
    let side = (modules + quiet * 2) * scale;
    let mut rgba = vec![255u8; side * side * 4];
    let colors = code.to_colors();
    for y in 0..modules {
        for x in 0..modules {
            if colors[y * modules + x] != qrcode::Color::Dark {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    let px = (x + quiet) * scale + dx;
                    let py = (y + quiet) * scale + dy;
                    let i = (py * side + px) * 4;
                    rgba[i] = 12;
                    rgba[i + 1] = 12;
                    rgba[i + 2] = 14;
                    rgba[i + 3] = 255;
                }
            }
        }
    }
    Ok(Pixels::from_rgba(side as u32, side as u32, rgba))
}

pub fn connect(s: &mut State) {
    apply_pairing_link(s);
    if s.token_string().is_empty() {
        s.connect_error = "Enter the pairing token printed by open-deck-server".into();
        return;
    }
    if let Some(cancel) = &s.cancel {
        cancel.store(true, Ordering::SeqCst);
    }
    s.conn_id = s.conn_id.wrapping_add(1);
    let conn_id = s.conn_id;
    let cancel = Arc::new(AtomicBool::new(false));
    s.cancel = Some(Arc::clone(&cancel));
    s.connecting = true;
    s.connected = false;
    s.connect_error.clear();
    s.notice.clear();

    let qr_host = if matches!(s.host_string().as_str(), "127.0.0.1" | "localhost" | "::1") {
        lan_ip()
    } else {
        s.host_string()
    };
    s.qr_host = qr_host.clone();
    s.qr_payload = format!(
        "opendeck://connect?host={}&port={}&token={}",
        encoded_token(&qr_host),
        encoded_token(&s.port_string()),
        encoded_token(&s.token_string())
    );
    s.qr = qr_pixels(&s.qr_payload).unwrap_or_else(|_| Pixels::new());

    let (ws_tx, ws_rx) = mpsc::unbounded_channel();
    s.ws_tx = Some(ws_tx);
    let handle = s.handle.clone();
    start_websocket(
        s.ws_url(),
        conn_id,
        Arc::clone(&cancel),
        ws_rx,
        handle.clone(),
    );
    start_polling(s.base_url(), s.token_string(), conn_id, cancel, handle);
}

pub fn disconnect(s: &mut State) {
    if let Some(cancel) = &s.cancel {
        cancel.store(true, Ordering::SeqCst);
    }
    s.conn_id = s.conn_id.wrapping_add(1);
    s.cancel = None;
    s.ws_tx = None;
    s.connected = false;
    s.connecting = false;
    s.screen = Screen::Connect;
    s.connect_error.clear();
    s.hello = None;
}

fn start_websocket(
    url: String,
    conn_id: u64,
    cancel: Arc<AtomicBool>,
    mut outbound: mpsc::UnboundedReceiver<String>,
    handle: Option<rune::AppHandle<State>>,
) {
    let Some(handle) = handle else { return };
    let (frame_tx, frame_rx) = std_mpsc::sync_channel::<(u64, Vec<u8>)>(2);
    let frame_handle = handle.clone();
    let _ = thread::Builder::new()
        .name("opendeck frame decoder".into())
        .spawn(move || {
            frame_decoder_loop(frame_rx, frame_handle);
        });
    let _ = rune::task::spawn_background("opendeck websocket", move || {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(_) => return,
        };
        runtime.block_on(async move {
            let result = websocket_loop(
                url,
                conn_id,
                Arc::clone(&cancel),
                &mut outbound,
                handle.clone(),
                frame_tx,
            )
            .await;
            if !cancel.load(Ordering::SeqCst) {
                let message = result.err().unwrap_or_else(|| "Connection closed".into());
                handle.update_if(move |s, _| {
                    if s.conn_id != conn_id
                        || s.cancel.as_ref().is_none_or(|c| c.load(Ordering::SeqCst))
                    {
                        return false;
                    }
                    s.connected = false;
                    s.connecting = false;
                    s.ws_tx = None;
                    if s.screen == Screen::Console {
                        s.notice = format!("Disconnected: {message}");
                    } else {
                        s.connect_error = message.clone();
                    }
                    true
                });
            }
        });
    });
}

async fn websocket_loop(
    url: String,
    conn_id: u64,
    cancel: Arc<AtomicBool>,
    outbound: &mut mpsc::UnboundedReceiver<String>,
    handle: rune::AppHandle<State>,
    frame_tx: std_mpsc::SyncSender<(u64, Vec<u8>)>,
) -> Result<(), String> {
    let (socket, _) = tokio_tungstenite::connect_async(&url)
        .await
        .map_err(|e| format!("Unable to connect: {e}"))?;
    let (mut write, mut read) = socket.split();
    let hello = json!({
        "type": "hello",
        "name": "OpenDeck Desktop",
        "version": 1,
    });
    write
        .send(Message::Text(hello.to_string().into()))
        .await
        .map_err(|e| e.to_string())?;
    handle.update_if(move |s, tx| {
        if s.conn_id != conn_id {
            return false;
        }
        s.connecting = false;
        s.connected = true;
        s.screen = Screen::Console;
        s.notice.clear();
        tx.instant();
        true
    });
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Ok(());
        }
        tokio::select! {
            outgoing = outbound.recv() => {
                match outgoing {
                    Some(text) => write.send(Message::Text(text.into())).await.map_err(|e| e.to_string())?,
                    None => return Ok(()),
                }
            }
            incoming = read.next() => {
                match incoming {
                    Some(Ok(Message::Binary(bytes))) => {
                        let _ = frame_tx.try_send((conn_id, bytes.to_vec()));
                    },
                    Some(Ok(Message::Text(text))) => handle_server_text(text.as_str(), conn_id, handle.clone()),
                    Some(Ok(Message::Close(_))) | None => return Ok(()),
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return Err(e.to_string()),
                }
            }
        }
    }
}

fn frame_decoder_loop(rx: std_mpsc::Receiver<(u64, Vec<u8>)>, handle: rune::AppHandle<State>) {
    while let Ok((mut conn_id, mut bytes)) = rx.recv() {
        while let Ok((next_conn_id, next_bytes)) = rx.try_recv() {
            conn_id = next_conn_id;
            bytes = next_bytes;
        }
        decode_frame(&bytes, conn_id, handle.clone());
    }
}

fn decode_frame(bytes: &[u8], conn_id: u64, handle: rune::AppHandle<State>) {
    let compressed_len = bytes.len();
    let image = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)
        .or_else(|_| image::load_from_memory(bytes));
    let Ok(image) = image else { return };
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let bytes = rgba.into_raw();
    handle.update_if(move |s, _| {
        if s.conn_id != conn_id {
            return false;
        }
        s.frame.set(width, height, bytes);
        s.frame_seq = s.frame_seq.wrapping_add(1);
        s.frame_bytes = compressed_len;
        true
    });
}

fn handle_server_text(text: &str, conn_id: u64, handle: rune::AppHandle<State>) {
    let Ok(event) = serde_json::from_str::<ServerEvent>(text) else {
        return;
    };
    handle.update_if(move |s, _| {
        if s.conn_id != conn_id {
            return false;
        }
        match event {
            ServerEvent::Hello(hello) => s.hello = Some(hello),
            ServerEvent::Stats(stats) => s.stats = Some(*stats),
            ServerEvent::Error { message } => s.notice = message,
            ServerEvent::Other => return false,
        }
        true
    });
}

fn start_polling(
    base: String,
    token: String,
    conn_id: u64,
    cancel: Arc<AtomicBool>,
    handle: Option<rune::AppHandle<State>>,
) {
    let Some(handle) = handle else { return };
    let _ = rune::task::spawn_background("opendeck http poll", move || {
        loop {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            poll_once(&base, &token, conn_id, &handle);
            for _ in 0..50 {
                if cancel.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    });
}

fn update<T: Send + 'static>(
    handle: &rune::AppHandle<State>,
    conn_id: u64,
    value: T,
    apply: impl Fn(&mut State, T) + Send + 'static,
) {
    handle.update_if(move |s, _| {
        if s.conn_id != conn_id {
            return false;
        }
        apply(s, value);
        true
    });
}

fn poll_once(base: &str, token: &str, conn_id: u64, handle: &rune::AppHandle<State>) {
    if let Ok(v) = get_json::<StatusMsg>(base, "/status", token) {
        update(handle, conn_id, v, |s, v| s.status = Some(v));
    }
    if let Ok(v) = get_json::<Vec<DeviceInfo>>(base, "/devices", token) {
        update(handle, conn_id, v, |s, v| s.devices = Some(v));
    }
    if let Ok(v) = get_json::<Vec<ActionInfo>>(base, "/actions", token) {
        update(handle, conn_id, v, |s, v| s.actions = Some(v));
    }
    if let Ok(v) = get_json::<Vec<PortEntry>>(base, "/ports", token) {
        update(handle, conn_id, v, |s, v| s.ports = Some(v));
    }
    if let Ok(v) = get_json::<Vec<AppEntry>>(base, "/apps", token) {
        update(handle, conn_id, v, |s, v| s.apps = Some(v));
    }
    if let Ok(v) = get_json::<Vec<ClipboardEntry>>(base, "/clipboard", token) {
        update(handle, conn_id, v, |s, v| s.clipboard = Some(v));
    }
    if let Ok(v) = get_json::<ControlsResponse>(base, "/controls", token) {
        update(handle, conn_id, v, |s, v| s.controls = Some(v));
    }
    if let Ok(v) = get_json::<WorkspacesResponse>(base, "/workspaces", token) {
        update(handle, conn_id, v, |s, v| s.workspaces = Some(v));
    }
}

pub fn post_action(s: &mut State, path: impl Into<String>, body: serde_json::Value) {
    let path = path.into();
    let base = s.base_url();
    let token = s.token_string();
    let conn_id = s.conn_id;
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.notice.clear();
    let _ = rune::task::spawn("opendeck api action", move || {
        let result = send_json(&base, "POST", &path, &token, Some(body));
        handle.update_if(move |s, _| {
            if s.conn_id != conn_id {
                return false;
            }
            s.notice = match result {
                Ok(text) => format!("{path}: {text}"),
                Err(error) => format!("{path}: {error}"),
            };
            true
        });
    });
}

pub fn delete_action(s: &mut State, path: impl Into<String>) {
    let path = path.into();
    let base = s.base_url();
    let token = s.token_string();
    let conn_id = s.conn_id;
    let Some(handle) = s.handle.clone() else {
        return;
    };
    let _ = rune::task::spawn("opendeck api delete", move || {
        let result = send_json(&base, "DELETE", &path, &token, None);
        handle.update_if(move |s, _| {
            if s.conn_id != conn_id {
                return false;
            }
            s.notice = match result {
                Ok(text) => format!("{path}: {text}"),
                Err(error) => format!("{path}: {error}"),
            };
            true
        });
    });
}

pub fn refresh_once(s: &mut State) {
    let base = s.base_url();
    let token = s.token_string();
    let conn_id = s.conn_id;
    let Some(handle) = s.handle.clone() else {
        return;
    };
    let _ = rune::task::spawn("opendeck refresh", move || {
        poll_once(&base, &token, conn_id, &handle);
    });
}

pub fn fetch_ip(s: &mut State) {
    if s.ip_info.is_some() {
        return;
    }
    let base = s.base_url();
    let token = s.token_string();
    let conn_id = s.conn_id;
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.ip_error.clear();
    let _ = rune::task::spawn("opendeck ip lookup", move || {
        let result = get_json::<IpResponse>(&base, "/net/ip", &token);
        handle.update_if(move |s, _| {
            if s.conn_id != conn_id {
                return false;
            }
            match result {
                Ok(info) => {
                    s.ip_info = Some(info);
                    s.ip_error.clear();
                }
                Err(error) => s.ip_error = error,
            }
            true
        });
    });
}

pub fn fetch_dns(s: &mut State) {
    let domain = s.dns_domain.text.trim().to_string();
    if domain.is_empty() {
        return;
    }
    let base = s.base_url();
    let token = s.token_string();
    let conn_id = s.conn_id;
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.dns_error.clear();
    s.dns_result = None;
    let path = format!(
        "/net/dns?domain={}",
        url::form_urlencoded::byte_serialize(domain.as_bytes()).collect::<String>()
    );
    let _ = rune::task::spawn("opendeck dns lookup", move || {
        let result = get_json::<DnsResult>(&base, &path, &token);
        handle.update_if(move |s, _| {
            if s.conn_id != conn_id {
                return false;
            }
            match result {
                Ok(result) => {
                    s.dns_result = Some(result);
                    s.dns_error.clear();
                }
                Err(error) => s.dns_error = error,
            }
            true
        });
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn websocket_connect_smoke() {
        let Some(url) = std::env::var("OPENDECK_TEST_WS").ok() else {
            return;
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (mut socket, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
            futures_util::SinkExt::send(
                &mut socket,
                tokio_tungstenite::tungstenite::Message::Text(
                    "{\"type\":\"hello\",\"name\":\"test\",\"version\":1}".into(),
                ),
            )
            .await
            .unwrap();
            use futures_util::StreamExt;
            use tokio_tungstenite::tungstenite::Message;
            let mut saw_frame = false;
            let mut saw_json = false;
            for _ in 0..30 {
                let Some(Ok(message)) = socket.next().await else {
                    break;
                };
                match message {
                    Message::Binary(bytes) => {
                        image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
                            .unwrap();
                        saw_frame = true;
                    }
                    Message::Text(text) => {
                        serde_json::from_str::<crate::types::ServerEvent>(&text).unwrap();
                        saw_json = true;
                    }
                    _ => {}
                }
                if saw_frame && saw_json {
                    break;
                }
            }
            assert!(saw_frame, "no JPEG frame received");
            assert!(saw_json, "no JSON server message received");
        });
    }
}
