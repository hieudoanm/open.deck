//! open-deck-server: streams the primary monitor to OpenDeck mobile clients
//! and injects their input back into the OS.

mod figlet;

mod actions;
mod capture;
mod clipboard;
mod controls;
mod hostinfo;
mod input;
mod netinfo;
mod stats;
mod tls;
mod tui;
mod workspaces;

// The wire protocol, token store, and pure auth helpers live in the library
// target so integration tests can exercise them; the binary re-uses them.
pub(crate) use open_deck_core::{auth, protocol, tokens};

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, Path as AxumPath, Query, Request, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use rand::distr::{Alphanumeric, SampleString};
use serde::Deserialize;
use tokio::sync::{broadcast, mpsc, oneshot};
use tower_http::cors::CorsLayer;
use tracing::{error, info, warn};

/// Baseline browser hardening headers on every response (web UI included).
/// No CSP: the Vite bundle's inline/module wiring would need auditing first.
async fn security_headers(req: Request, next: axum::middleware::Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    let set = |h: &mut axum::http::HeaderMap, name: &'static str, value: &'static str| {
        h.insert(
            axum::http::HeaderName::from_static(name),
            axum::http::HeaderValue::from_static(value),
        );
    };
    set(h, "x-content-type-options", "nosniff");
    set(h, "referrer-policy", "no-referrer");
    set(h, "x-frame-options", "DENY");
    res
}

/// Auth middleware: rejects unauthenticated API requests before they reach
/// a handler. CORS preflights (`OPTIONS`) pass through untouched.
///
/// `view`-scoped tokens may only reach the WebSocket stream and
/// `GET /status`; every other API path gets 403.
async fn auth_gate(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    req: Request,
    next: axum::middleware::Next,
) -> Response {
    if req.method() == axum::http::Method::OPTIONS || !auth::is_protected_path(req.uri().path()) {
        return next.run(req).await;
    }
    let ip = addr.ip();
    if state.auth.is_throttled(ip) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "too many failed auth attempts, retry later",
        )
            .into_response();
    }
    let provided = params
        .get("token")
        .cloned()
        .or_else(|| {
            headers
                .get("x-opendeck-token")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        })
        .unwrap_or_default();
    match state.tokens.find(&provided) {
        Some(auth) => {
            state.auth.clear(ip);
            if auth.scope == tokens::Scope::View
                && !auth::view_allowed(req.method(), req.uri().path())
            {
                return (
                    StatusCode::FORBIDDEN,
                    "view-only token: this endpoint requires full access",
                )
                    .into_response();
            }
            next.run(req).await
        }
        None => {
            state.auth.record_failure(ip);
            (StatusCode::UNAUTHORIZED, "invalid pairing token").into_response()
        }
    }
}

use actions::ActionEngine;
use capture::{CaptureConfig, CaptureStats, MonitorInfo, spawn_capture};
use open_deck_core::protocol::{ClientMessage, Frame, ServerMessage};

/// Client → server WS messages are small JSON control frames; cap both the
/// assembled message and individual frames so a token holder can't exhaust
/// memory with giant payloads.
const MAX_WS_MESSAGE: usize = 64 * 1024;
/// Server pings clients on this cadence; a client that stops answering
/// (dead socket) is dropped after `WS_IDLE_TIMEOUT`.
const WS_PING_INTERVAL: Duration = Duration::from_secs(30);
const WS_IDLE_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Parser)]
#[command(name = "open-deck-server", about = "OpenDeck companion server")]
struct Args {
    /// Port to listen on.
    #[arg(long, default_value_t = 47821)]
    port: u16,

    /// Stream frames per second.
    #[arg(long, default_value_t = 15)]
    fps: u32,

    /// JPEG quality 1-100.
    #[arg(long, default_value_t = 70)]
    quality: u8,

    /// Max stream width in pixels (height scales to keep aspect).
    #[arg(long, default_value_t = 1280)]
    max_width: u32,

    /// Pairing token. Generated randomly if not provided
    /// (also read from OPENSDECK_TOKEN).
    #[arg(long, env = "OPENSDECK_TOKEN")]
    token: Option<String>,

    /// Bind address.
    #[arg(long, default_value = "0.0.0.0")]
    bind: String,

    /// Path to a JSON actions file. Defaults to
    /// $XDG_CONFIG_HOME/opendeck/actions.json (or ~/.config/opendeck/actions.json).
    #[arg(long)]
    actions: Option<PathBuf>,

    /// Run the interactive terminal UI instead of the startup banner.
    #[arg(long)]
    tui: bool,

    /// HTTPS/WSS port for the web UI (secure context — required for the
    /// browser Screen Wake Lock API). TLS is always enabled; this only
    /// changes the port. Defaults to --port + 1.
    #[arg(long)]
    tls_port: Option<u16>,

    /// Serve only the TLS listener — no plaintext ws:// on --port. Clients
    /// must use wss:// (requires the self-signed CA to be trusted on the
    /// device, e.g. the /opendeck-cert.cer profile flow).
    #[arg(long)]
    tls_only: bool,
}

/// A connected client device, surfaced via GET /devices.
struct Device {
    id: u64,
    name: String,
    addr: SocketAddr,
    connected_at: u64,
    /// Which pairing token this device authenticated with (for display and
    /// revocation kick).
    token_id: u64,
    kick: oneshot::Sender<()>,
}

impl Device {
    fn info(&self, token_name: &str) -> DeviceInfo {
        DeviceInfo {
            id: self.id,
            name: self.name.clone(),
            addr: self.addr.to_string(),
            connected_at: self.connected_at,
            token_name: token_name.to_string(),
        }
    }
}

#[derive(serde::Serialize)]
struct DeviceInfo {
    id: u64,
    name: String,
    addr: String,
    connected_at: u64,
    /// Name of the pairing token this device used ("primary" or a minted name).
    token_name: String,
}

struct AppState {
    /// The bootstrap pairing token secret — kept for banner/TUI display;
    /// authentication itself goes through `tokens`.
    token: String,
    auth: auth::AuthGate,
    /// Named pairing tokens with full/view scopes (see `tokens.rs`).
    tokens: tokens::TokenStore,
    frames: broadcast::Sender<Arc<Frame>>,
    monitor: MonitorInfo,
    fps: u32,
    input_tx: mpsc::UnboundedSender<ClientMessage>,
    clients: Arc<AtomicUsize>,
    devices: Arc<Mutex<HashMap<u64, Device>>>,
    next_id: AtomicU64,
    actions: Arc<ActionEngine>,
    stats: broadcast::Sender<ServerMessage>,
    latest_stats: stats::SharedStats,
    clipboard: clipboard::SharedClipboard,
    workspaces: workspaces::SharedStore,
    capture_stats: Arc<CaptureStats>,
    /// DER bytes of the self-signed cert, served at /opendeck-cert.cer so
    /// phones can install and trust it (enables HTTPS wake lock).
    tls_cert: Option<Arc<Vec<u8>>>,
}

#[derive(serde::Serialize)]
struct Status {
    clients: usize,
    desktop_width: u32,
    desktop_height: u32,
    fps: u32,
    /// Latest host stats snapshot (same shape as the WS `stats` message) so
    /// desktop apps can render a compact host meter without a socket.
    #[serde(skip_serializing_if = "Option::is_none")]
    stats: Option<ServerMessage>,
}

#[derive(Deserialize)]
struct RunActionRequest {
    name: String,
}

#[derive(Deserialize)]
struct KillRequest {
    pid: u32,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
struct OpenUrlRequest {
    url: String,
}

#[derive(Deserialize)]
struct ControlActRequest {
    id: String,
    action: String,
    value: Option<i64>,
}

#[tokio::main]
async fn main() -> Result<()> {
    eprintln!("{}", figlet::self_banner());
    // ureq and axum-server's tls-rustls pull in both rustls crypto providers
    // (aws-lc-rs and ring); rustls refuses to auto-pick, so install one.
    let _ = rustls::crypto::CryptoProvider::install_default(
        rustls::crypto::aws_lc_rs::default_provider(),
    );
    let args = Args::parse();
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    let mut tui_log_rx = None;
    if args.tui {
        let (tap, rx) = tui::log_channel();
        tui_log_rx = Some(rx);
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(tap)
            .with_ansi(false)
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }

    let custom_token = args.token.is_some();
    let token = args.token.unwrap_or_else(|| {
        // 24 uppercase alphanumeric chars ≈ 124 bits — brute-forcing the
        // pairing token over the LAN is not feasible.
        Alphanumeric
            .sample_string(&mut rand::rng(), 24)
            .to_uppercase()
    });
    // An empty token would make token_eq("", "") pass for every request —
    // refuse to start rather than run wide open.
    if token.is_empty() {
        anyhow::bail!("pairing token must not be empty");
    }
    if custom_token && token.len() < 16 {
        warn!(
            "custom pairing token is shorter than 16 characters — \
             anyone on the network who guesses it gets full remote control"
        );
    }

    let capture_stats = Arc::new(CaptureStats::default());
    let (frames, monitor) = spawn_capture(
        CaptureConfig {
            fps: args.fps,
            quality: args.quality.clamp(1, 100),
            max_width: args.max_width,
            max_height: args.max_width * 2,
        },
        capture_stats.clone(),
    )?;

    let input_tx = input::spawn_input_thread();
    let actions = Arc::new(ActionEngine::load(args.actions.as_deref())?);
    info!(count = actions.list().len(), "actions loaded");
    let (stats_tx, latest_stats) = stats::spawn_stats();
    let clipboard_state = clipboard::new_state();
    clipboard::spawn_poller(clipboard_state.clone());
    let workspace_store = workspaces::WorkspaceStore::load()
        .map(std::sync::Mutex::new)
        .map(std::sync::Arc::new)
        .unwrap_or_else(|e| {
            tracing::warn!("workspaces store unavailable: {e}");
            std::sync::Arc::new(std::sync::Mutex::new(workspaces::WorkspaceStore::empty()))
        });

    // TLS is always on: the web UI gets a secure context so iOS Screen Wake
    // Lock works. The cert is generated once and persisted per user.
    let tls_files = {
        let ip = lan_ip().and_then(|s| s.parse::<IpAddr>().ok());
        tls::ensure(ip)?
    };

    let state = Arc::new(AppState {
        token: token.clone(),
        auth: auth::AuthGate::default(),
        tokens: tokens::TokenStore::new(token.clone()),
        frames,
        monitor,
        fps: args.fps,
        input_tx,
        clients: Arc::new(AtomicUsize::new(0)),
        devices: Arc::new(Mutex::new(HashMap::new())),
        next_id: AtomicU64::new(1),
        actions,
        stats: stats_tx,
        latest_stats,
        clipboard: clipboard_state,
        workspaces: workspace_store,
        capture_stats,
        tls_cert: Some(Arc::new(tls_files.cert_der.clone())),
    });

    let app = Router::new()
        .route("/", get(web_index_handler))
        .route("/{*path}", get(web_asset_handler))
        .route("/health", get(|| async { "ok" }))
        .route("/opendeck-cert.cer", get(cert_handler))
        .route("/status", get(status_handler))
        .route("/devices", get(devices_handler))
        .route("/devices/{id}/disconnect", post(disconnect_handler))
        .route("/actions", get(actions_list_handler))
        .route("/actions/run", post(actions_run_handler))
        .route("/ports", get(ports_handler))
        .route("/ports/kill", post(ports_kill_handler))
        .route("/ports/check", get(ports_check_handler))
        .route("/ports/find", get(ports_find_handler))
        .route("/ports/scan", get(ports_scan_handler))
        .route("/net/ip", get(net_ip_handler))
        .route("/net/dns", get(net_dns_handler))
        .route("/net/ping", get(net_ping_handler))
        .route("/net/whois", get(net_whois_handler))
        .route("/net/http", get(net_http_handler))
        .route("/net/status", get(net_status_handler))
        .route("/system/env", get(system_env_handler))
        .route("/system/path", get(system_path_handler))
        .route("/system/disk", get(system_disk_handler))
        .route("/open", post(open_handler))
        .route("/apps", get(apps_handler))
        .route("/clipboard", get(clipboard_get_handler))
        .route("/clipboard", post(clipboard_write_handler))
        .route("/clipboard", axum::routing::delete(clipboard_clear_handler))
        .route("/controls", get(controls_list_handler))
        .route("/controls", post(controls_act_handler))
        .route("/workspaces", get(workspaces_list_handler))
        .route("/workspaces", post(workspaces_capture_handler))
        .route("/workspaces/{id}/restore", post(workspaces_restore_handler))
        .route(
            "/workspaces/{id}",
            axum::routing::delete(workspaces_delete_handler),
        )
        .route("/ws", get(ws_handler))
        .route("/auth/tokens", get(auth_tokens_list_handler))
        .route("/auth/tokens", post(auth_tokens_create_handler))
        .route(
            "/auth/tokens/{id}",
            axum::routing::delete(auth_tokens_revoke_handler),
        )
        // Only the Tauri-wrapped web UI and the Vite dev server are
        // cross-origin clients; native apps don't use CORS at all.
        .layer(axum::middleware::from_fn(security_headers))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth_gate,
        ))
        .layer(
            CorsLayer::new()
                .allow_origin(tower_http::cors::AllowOrigin::predicate(|origin, _| {
                    matches!(
                        origin.to_str(),
                        Ok("tauri://localhost"
                            | "http://tauri.localhost"
                            | "https://tauri.localhost"
                            | "http://localhost:5173"
                            | "http://127.0.0.1:5173")
                    )
                }))
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::POST,
                    axum::http::Method::DELETE,
                    axum::http::Method::OPTIONS,
                ])
                .allow_headers([
                    axum::http::header::CONTENT_TYPE,
                    axum::http::HeaderName::from_static("x-opendeck-token"),
                ]),
        )
        .with_state(state.clone());

    let addr: SocketAddr = format!("{}:{}", args.bind, args.port)
        .parse()
        .context("invalid bind address")?;
    if !addr.ip().is_loopback() {
        warn!(
            "listening on {addr} — the pairing API is reachable by any device \
             that can route to this host; keep the token secret"
        );
    }
    let tls_port = args.tls_port.unwrap_or_else(|| args.port.saturating_add(1));

    // Print pairing info prominently — this is what the user types into
    // the phone/desktop app (or encodes as a QR code). The TUI shows the
    // same details interactively instead.
    if !args.tui {
        println!();
        println!("=== OpenDeck server is running ===");
        println!("  Pairing token : {token}");
        println!(
            "  Monitor       : {}x{} @ {}fps",
            monitor.width, monitor.height, args.fps
        );
        println!("  Actions       : GET /actions, POST /actions/run");
        println!("===============================");
        if args.tls_only {
            println!("  Plain WS       : disabled (--tls-only)");
        } else {
            println!("  WebSocket URL : ws://<this-pc>:{}", args.port);
            println!("  Path          : /ws?token=<token>");
        }
        println!("  HTTPS (wake lock) : https://<this-pc>:{tls_port}");
        println!("  WSS URL          : wss://<this-pc>:{tls_port}/ws?token=<token>");
        println!(
            "  TLS cert SHA-256 : {}",
            tls_fingerprint(&tls_files.cert_der)
        );
        if let Some(ip) = lan_ip() {
            // The QR opens the secure web UI so iOS wake lock works.
            let url = format!("https://{ip}:{tls_port}/?host={ip}&port={tls_port}&token={token}",);
            println!();
            println!("  Web UI (scan QR on your phone): {url}");
            println!("  CA cert for iPhone   : https://{ip}:{tls_port}/opendeck-cert.cer",);
            println!("  (Safari → install profile, then Settings → General →");
            println!("   About → Certificate Trust Settings → enable full trust)");
            if let Ok(code) = qrcode::QrCode::new(url.as_bytes()) {
                println!(
                    "{}",
                    code.render::<qrcode::render::unicode::Dense1x2>().build()
                );
            }
        }
        println!();
    }
    info!(%addr, "listening");

    {
        let config = axum_server::tls_rustls::RustlsConfig::from_pem_file(
            &tls_files.cert_pem,
            &tls_files.key_pem,
        )
        .await
        .context("cannot load TLS certificate")?;
        let tls_addr: SocketAddr = format!("{}:{}", args.bind, tls_port)
            .parse()
            .context("invalid TLS bind address")?;
        // Bind eagerly so a port conflict fails startup instead of leaving
        // a dead TLS task behind the banner.
        let listener = std::net::TcpListener::bind(tls_addr)
            .with_context(|| format!("cannot bind TLS address {tls_addr}"))?;
        info!(%tls_addr, "TLS listening");
        let app_tls = app.clone();
        tokio::spawn(async move {
            match axum_server::from_tcp_rustls(listener, config) {
                Ok(server) => {
                    if let Err(e) = server
                        .serve(app_tls.into_make_service_with_connect_info::<SocketAddr>())
                        .await
                    {
                        error!("TLS server failed: {e}");
                    }
                }
                Err(e) => error!("TLS server failed: {e}"),
            }
        });
    }

    let mut server = if args.tls_only {
        // No plaintext listener — everything goes through the TLS port.
        tokio::spawn(std::future::pending::<std::io::Result<()>>())
    } else {
        let listener = tokio::net::TcpListener::bind(addr).await?;
        tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        })
    };

    if args.tui {
        let shutdown = Arc::new(AtomicBool::new(false));
        let tui_ctx = tui::TuiContext {
            state: state.clone(),
            addr,
            monitor,
            fps: args.fps,
            quality: args.quality.clamp(1, 100),
            max_width: args.max_width,
            lan_ip: lan_ip(),
            capture_stats: state.capture_stats.clone(),
            log_rx: tui_log_rx.expect("TUI log receiver"),
            started: Instant::now(),
            shutdown: shutdown.clone(),
        };
        let mut tui = tokio::task::spawn_blocking(move || tui::run(tui_ctx));
        let result = tokio::select! {
            res = &mut server => {
                shutdown.store(true, Ordering::Relaxed);
                let _ = tui.await;
                match res {
                    Ok(inner) => inner.map_err(anyhow::Error::from),
                    Err(e) => Err(e.into()),
                }
            }
            res = &mut tui => {
                shutdown.store(true, Ordering::Relaxed);
                server.abort();
                let _ = server.await;
                match res {
                    Ok(inner) => inner,
                    Err(e) => Err(e.into()),
                }
            }
        };
        // The capture loop is a blocking task that never exits on its own;
        // leaving the runtime would wait for it, so quit the process directly
        // after the TUI has restored the terminal.
        match result {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{e:#}");
                std::process::exit(1);
            }
        }
    } else {
        server.await.context("server task")??;
    }
    Ok(())
}

/// Browser remote-desktop client, compiled into the binary so a single
/// The Vite build output in `web/` is embedded into the binary, so a
/// single `open-deck-server` executable serves both the API and the web UI.
static WEB_DIR: include_dir::Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/web");

fn web_content_type(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("webmanifest") => "application/manifest+json",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        Some("mp4") => "video/mp4",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn serve_web_file(rel: &str) -> Response {
    match WEB_DIR.get_file(rel) {
        Some(file) => {
            let ct = web_content_type(file.path().to_string_lossy().as_ref());
            // Vite fingerprints files under assets/ — safe to cache forever.
            // Everything else (index.html, manifest, icons, wake.mp4) must be
            // revalidated so refreshes pick up new UI builds.
            let cache = if rel.starts_with("assets/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            };
            (
                [
                    (axum::http::header::CONTENT_TYPE, ct),
                    (axum::http::header::CACHE_CONTROL, cache),
                ],
                file.contents(),
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn web_index_handler() -> Response {
    serve_web_file("index.html")
}

async fn web_asset_handler(AxumPath(path): AxumPath<String>) -> Response {
    let rel = path.trim_start_matches('/');
    if WEB_DIR.get_file(rel).is_some() {
        return serve_web_file(rel);
    }
    // SPA fallback: extensionless paths get the app shell.
    if !rel.contains('.') {
        return serve_web_file("index.html");
    }
    StatusCode::NOT_FOUND.into_response()
}

async fn status_handler(State(state): State<Arc<AppState>>) -> axum::Json<Status> {
    let stats = state
        .latest_stats
        .lock()
        .ok()
        .and_then(|guard| guard.clone());
    axum::Json(Status {
        clients: state.clients.load(Ordering::Relaxed),
        desktop_width: state.monitor.width,
        desktop_height: state.monitor.height,
        fps: state.fps,
        stats,
    })
}

/// Serves the self-signed CA cert so a phone can install it once and gain
/// a secure context (Screen Wake Lock) on the HTTPS port. 404s when the
/// server was started without --tls.
async fn cert_handler(State(state): State<Arc<AppState>>) -> Response {
    match &state.tls_cert {
        Some(der) => (
            [
                (
                    axum::http::header::CONTENT_TYPE,
                    "application/x-x509-ca-cert",
                ),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    "attachment; filename=\"opendeck-cert.cer\"",
                ),
            ],
            der.as_ref().clone(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn devices_handler(State(state): State<Arc<AppState>>) -> Json<Vec<DeviceInfo>> {
    let devices = state.devices.lock().unwrap();
    Json(
        devices
            .values()
            .map(|d| {
                let name = state
                    .tokens
                    .name_of(d.token_id)
                    .unwrap_or_else(|| "revoked".into());
                d.info(&name)
            })
            .collect::<Vec<_>>(),
    )
}

#[derive(Deserialize)]
struct CreateTokenRequest {
    name: String,
    /// "full" or "view"; defaults to "full".
    #[serde(default)]
    scope: Option<String>,
}

/// Minted once at creation — `GET /auth/tokens` never returns secrets.
#[derive(serde::Serialize)]
struct CreatedToken {
    id: u64,
    name: String,
    scope: tokens::Scope,
    token: String,
}

async fn auth_tokens_list_handler(
    State(state): State<Arc<AppState>>,
) -> Json<Vec<tokens::TokenInfo>> {
    Json(state.tokens.list())
}

async fn auth_tokens_create_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateTokenRequest>,
) -> Response {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 64 {
        return (StatusCode::BAD_REQUEST, "name must be 1-64 chars").into_response();
    }
    let scope = match req.scope.as_deref() {
        None | Some("full") => tokens::Scope::Full,
        Some("view") => tokens::Scope::View,
        Some(_) => {
            return (
                StatusCode::BAD_REQUEST,
                "scope must be \"full\" or \"view\"",
            )
                .into_response();
        }
    };
    let (id, secret) = state.tokens.create(name.to_string(), scope);
    Json(CreatedToken {
        id,
        name: name.to_string(),
        scope,
        token: secret,
    })
    .into_response()
}

async fn auth_tokens_revoke_handler(
    AxumPath(id): AxumPath<u64>,
    State(state): State<Arc<AppState>>,
) -> Response {
    if state.tokens.revoke(id).is_none() {
        return (StatusCode::BAD_REQUEST, "cannot revoke this token").into_response();
    }
    // Kick every device still holding the revoked credential.
    let kicks: Vec<oneshot::Sender<()>> = {
        let mut devices = state.devices.lock().unwrap();
        let stale: Vec<u64> = devices
            .iter()
            .filter(|(_, d)| d.token_id == id)
            .map(|(did, _)| *did)
            .collect();
        stale
            .into_iter()
            .filter_map(|did| devices.remove(&did).map(|d| d.kick))
            .collect()
    };
    for kick in kicks {
        let _ = kick.send(());
    }
    (StatusCode::OK, "revoked").into_response()
}

async fn disconnect_handler(
    AxumPath(id): AxumPath<u64>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let kick = {
        let mut devices = state.devices.lock().unwrap();
        devices.remove(&id).map(|d| d.kick)
    };
    match kick {
        Some(tx) => {
            let _ = tx.send(());
            (StatusCode::OK, "disconnected").into_response()
        }
        None => (StatusCode::NOT_FOUND, "unknown device").into_response(),
    }
}

async fn actions_list_handler(
    State(state): State<Arc<AppState>>,
) -> Json<Vec<actions::ActionInfo>> {
    Json(state.actions.list())
}

async fn actions_run_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RunActionRequest>,
) -> Response {
    // Auth is enforced by the `auth::gate` middleware on every API path.
    match state.actions.run(&req.name, &state.input_tx) {
        Ok(()) => (StatusCode::OK, format!("ran '{}'", req.name)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
    }
}

async fn ports_handler() -> Json<Vec<hostinfo::PortEntry>> {
    let ports = tokio::task::spawn_blocking(hostinfo::list_ports)
        .await
        .unwrap_or_default();
    Json(ports)
}

async fn apps_handler() -> Json<Vec<hostinfo::AppEntry>> {
    let apps = tokio::task::spawn_blocking(hostinfo::list_apps)
        .await
        .unwrap_or_default();
    Json(apps)
}

fn param(params: &HashMap<String, String>, key: &str) -> String {
    params.get(key).cloned().unwrap_or_default()
}

fn param_u64(params: &HashMap<String, String>, key: &str, default: u64) -> u64 {
    param(params, key).parse().unwrap_or(default)
}

/// `GET /ports/check?target=host:port&timeout=3` — TCP connect probe
/// (omni `port check`).
async fn ports_check_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let target = param(&params, "target");
    if target.is_empty() {
        return (StatusCode::BAD_REQUEST, "target=host:port is required").into_response();
    }
    let timeout = param_u64(&params, "timeout", 3).clamp(1, 30);
    let open = tokio::task::spawn_blocking(move || netinfo::check_port_open(&target, timeout))
        .await
        .unwrap_or(false);
    Json(serde_json::json!({ "target": param(&params, "target"), "open": open })).into_response()
}

/// `GET /ports/find?start=8000&end=9000` — first free localhost port
/// (omni `port find`).
async fn ports_find_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let start = param_u64(&params, "start", 8000) as u16;
    let end = param_u64(&params, "end", 9000) as u16;
    match tokio::task::spawn_blocking(move || netinfo::find_port(start, end)).await {
        Ok(Ok(port)) => Json(serde_json::json!({ "port": port })).into_response(),
        Ok(Err(e)) => (StatusCode::NOT_FOUND, e.to_string()).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// `GET /ports/scan?host=&ports=22,80,443|8000-8100&timeout=2` — open-port
/// scan (omni `port scan`).
async fn ports_scan_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let host = param(&params, "host");
    let ports = param(&params, "ports");
    let timeout = param_u64(&params, "timeout", 2).clamp(1, 10);
    let host_scan = host.clone();
    let result =
        tokio::task::spawn_blocking(move || netinfo::scan_ports(&host_scan, &ports, timeout))
            .await
            .unwrap_or(netinfo::ScanResult {
                host,
                open_ports: Vec::new(),
            });
    Json(result).into_response()
}

/// `GET /net/ip` — public IP geo (ipify → ipinfo.io → ipapi.co) plus LAN
/// interface addresses (omni `net ip`).
async fn net_ip_handler() -> Json<netinfo::IpResponse> {
    let info = tokio::task::spawn_blocking(netinfo::ip_info)
        .await
        .unwrap_or(netinfo::IpResponse {
            public: None,
            interfaces: Vec::new(),
        });
    Json(info)
}

/// `GET /net/dns?domain=&type=a,aaaa,cname,mx,ns,txt` — DNS records via
/// the host's configured nameservers (omni `net ip dns`).
async fn net_dns_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let domain = param(&params, "domain");
    if domain.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "domain is required").into_response();
    }
    let record_type = param(&params, "type");
    match tokio::task::spawn_blocking(move || netinfo::dns_lookup(&domain, &record_type)).await {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// `GET /net/ping?host=&port=80&count=4&timeout=5` — TCP connect latency
/// (omni `net ping`; `timeout` in seconds).
async fn net_ping_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let host = param(&params, "host");
    if host.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "host is required").into_response();
    }
    let port = param_u64(&params, "port", 80) as u16;
    let count = param_u64(&params, "count", 4) as u32;
    let timeout = param(&params, "timeout").parse::<f64>().unwrap_or(5.0);
    match tokio::task::spawn_blocking(move || netinfo::tcp_ping(&host, port, count, timeout)).await
    {
        Ok(Ok(summary)) => Json(summary).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// `GET /net/whois?domain=&server=` — whois lookup (omni `net whois`).
async fn net_whois_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let domain = param(&params, "domain");
    let server = param(&params, "server");
    match tokio::task::spawn_blocking(move || netinfo::whois(&domain, &server)).await {
        Ok(Ok(text)) => ([("content-type", "text/plain; charset=utf-8")], text).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// `GET /net/http?url=&method=GET&data=&header=k:v,k2:v2` — fetch a URL
/// through the host (omni `net http`).
async fn net_http_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let url = param(&params, "url");
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return (StatusCode::BAD_REQUEST, "url must be http(s)").into_response();
    }
    let method = param(&params, "method");
    let method = if method.is_empty() {
        "GET".to_string()
    } else {
        method
    };
    let data = param(&params, "data");
    let body = (!data.is_empty()).then(|| data.into_bytes());
    let headers: Vec<(String, String)> = param(&params, "header")
        .split(',')
        .filter_map(|h| {
            let (k, v) = h.trim().split_once(':')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    match tokio::task::spawn_blocking(move || {
        netinfo::http_fetch(&method, &url, body.as_deref(), &headers)
    })
    .await
    {
        Ok(Ok((status, content_type, bytes))) => Json(serde_json::json!({
            "status": status,
            "content_type": content_type,
            "body": String::from_utf8_lossy(&bytes),
        }))
        .into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// `GET /net/status` — statuspage.io probes for common SaaS/dev services
/// (omni `net status`).
async fn net_status_handler() -> Json<Vec<netinfo::ServiceStatus>> {
    let statuses = tokio::task::spawn_blocking(netinfo::service_statuses)
        .await
        .unwrap_or_default();
    Json(statuses)
}

/// `GET /system/env?prefix=&sort=` — environment variables.
async fn system_env_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let prefix = param(&params, "prefix");
    let sort = param(&params, "sort") == "true" || param(&params, "sort") == "1";
    let entries = tokio::task::spawn_blocking(move || hostinfo::env_vars(&prefix, sort))
        .await
        .unwrap_or_default();
    Json(entries).into_response()
}

/// `GET /system/path?command=&sort=` — PATH dirs, or resolve `command` to
/// its executable path (omni `system path`).
async fn system_path_handler(Query(params): Query<HashMap<String, String>>) -> Response {
    let command = param(&params, "command");
    let sort = param(&params, "sort") == "true" || param(&params, "sort") == "1";
    match tokio::task::spawn_blocking(move || hostinfo::path_info(&command, sort)).await {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(e)) => (StatusCode::NOT_FOUND, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// `GET /system/disk?filter=&sort=` — per-mount disk usage (omni
/// `system disk`).
async fn system_disk_handler(
    Query(params): Query<HashMap<String, String>>,
) -> Json<Vec<hostinfo::DiskEntry>> {
    let filter = param(&params, "filter");
    let sort = param(&params, "sort") == "true" || param(&params, "sort") == "1";
    let entries = tokio::task::spawn_blocking(move || hostinfo::disk_list(&filter, sort))
        .await
        .unwrap_or_default();
    Json(entries)
}

async fn ports_kill_handler(Json(req): Json<KillRequest>) -> Response {
    match tokio::task::spawn_blocking(move || hostinfo::kill_process(req.pid, req.force)).await {
        Ok(Ok(())) => (StatusCode::OK, "terminated").into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Open a URL in the host's default browser. The OS opener commands reuse a
/// running browser instance when one exists.
async fn open_handler(Json(req): Json<OpenUrlRequest>) -> Response {
    let url = req.url.trim().to_string();
    let valid = url.starts_with("https://") || url.starts_with("http://");
    if !valid || url.len() > 2048 {
        return (StatusCode::BAD_REQUEST, "url must be http(s)").into_response();
    }
    let result = tokio::task::spawn_blocking(move || open_url(url)).await;
    match result {
        Ok(Ok(())) => (StatusCode::OK, "opened").into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

fn open_url(url: String) -> std::result::Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&url);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", &url]);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&url);
        c
    };
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to open browser: {e}"))
}

async fn clipboard_get_handler(State(state): State<Arc<AppState>>) -> Response {
    let items = state
        .clipboard
        .lock()
        .map(|g| g.snapshot())
        .unwrap_or_default();
    Json(items).into_response()
}

async fn clipboard_write_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<clipboard::ClipboardWrite>,
) -> Response {
    let write_text = req.content.clone();
    let record_text = req.content.clone();
    match tokio::task::spawn_blocking(move || clipboard::write_clipboard_text_pub(&write_text))
        .await
    {
        Ok(Ok(())) => {
            if let Ok(mut guard) = state.clipboard.lock() {
                guard.record(record_text);
            }
            (StatusCode::OK, "copied").into_response()
        }
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn clipboard_clear_handler(State(state): State<Arc<AppState>>) -> Response {
    if let Ok(mut guard) = state.clipboard.lock() {
        guard.clear();
    }
    (StatusCode::OK, "cleared").into_response()
}

async fn controls_list_handler() -> Json<ControlsResponse> {
    let controls = tokio::task::spawn_blocking(controls::list_controls)
        .await
        .unwrap_or_default();
    Json(ControlsResponse {
        platform: std::env::consts::OS.to_string(),
        controls,
    })
}

async fn controls_act_handler(Json(req): Json<ControlActRequest>) -> Response {
    let (id, action, value) = (req.id, req.action, req.value);
    match tokio::task::spawn_blocking(move || controls::act(&id, &action, value)).await {
        Ok(Ok(())) => (StatusCode::OK, "ok").into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(serde::Serialize)]
struct ControlsResponse {
    platform: String,
    controls: Vec<controls::ControlInfo>,
}

// ---- Workspaces (window layout save/restore) ----

#[derive(serde::Deserialize)]
struct WorkspaceCaptureRequest {
    name: Option<String>,
}

async fn workspaces_list_handler(State(state): State<Arc<AppState>>) -> Response {
    let store = state.workspaces.clone();
    let workspaces =
        tokio::task::spawn_blocking(move || store.lock().map(|s| s.list()).unwrap_or_default())
            .await
            .unwrap_or_default();
    let mut resp = tokio::task::spawn_blocking(workspaces::status)
        .await
        .unwrap_or(workspaces::WorkspacesResponse {
            supported: false,
            permission: workspaces::Permission::Unsupported,
            workspaces: Vec::new(),
        });
    resp.workspaces = workspaces;
    Json(resp).into_response()
}

async fn workspaces_capture_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<WorkspaceCaptureRequest>,
) -> Response {
    let store = state.workspaces.clone();
    let name = req.name.unwrap_or_default();
    match tokio::task::spawn_blocking(move || {
        let mut guard = store.lock().map_err(|e| e.to_string())?;
        workspaces::capture(&mut guard, &name)
    })
    .await
    {
        Ok(Ok(ws)) => Json(ws).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn workspaces_restore_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let store = state.workspaces.clone();
    match tokio::task::spawn_blocking(move || {
        let guard = store.lock().map_err(|e| e.to_string())?;
        workspaces::restore(&guard, &id)
    })
    .await
    {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn workspaces_delete_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let removed = tokio::task::spawn_blocking(move || {
        state
            .workspaces
            .lock()
            .map(|mut s| s.delete(&id))
            .unwrap_or(false)
    })
    .await
    .unwrap_or(false);
    if removed {
        (StatusCode::OK, "deleted").into_response()
    } else {
        (StatusCode::NOT_FOUND, "workspace not found").into_response()
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<HashMap<String, String>>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let provided = params.get("token").cloned().unwrap_or_default();
    // The auth middleware already gates /ws; keep this as defense in depth.
    // find() compares in constant time.
    let Some(auth) = state.tokens.find(&provided) else {
        warn!("rejected WS client: bad token");
        return (StatusCode::UNAUTHORIZED, "invalid pairing token").into_response();
    };
    ws.max_message_size(MAX_WS_MESSAGE)
        .max_frame_size(MAX_WS_MESSAGE)
        .on_upgrade(move |socket| handle_socket(socket, state, addr, auth))
}

/// Messages the sender half can push to the client.
enum Outbound {
    Json(String),
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn handle_socket(
    socket: WebSocket,
    state: Arc<AppState>,
    addr: SocketAddr,
    auth: tokens::AuthToken,
) {
    state.clients.fetch_add(1, Ordering::Relaxed);
    let _guard = ClientGuard(state.clients.clone());

    let view_only = auth.scope == tokens::Scope::View;
    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    let (kick_tx, mut kick_rx) = oneshot::channel::<()>();
    {
        let mut devices = state.devices.lock().unwrap();
        devices.insert(
            id,
            Device {
                id,
                name: String::new(),
                addr,
                connected_at: now_unix(),
                token_id: auth.id,
                kick: kick_tx,
            },
        );
    }
    let _device_guard = DeviceGuard {
        devices: state.devices.clone(),
        id,
    };

    let (mut sink, mut stream) = socket.split();
    let mut frames_rx = state.frames.subscribe();
    let mut stats_rx = state.stats.subscribe();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Outbound>();

    // Sender task: hello → frames + any JSON replies (pong, errors).
    let sender_state = state.clone();
    let sender = tokio::spawn(async move {
        // Protocol-level pings keep NAT mappings alive and let the receiver
        // side detect dead clients; standard WS stacks auto-pong.
        let mut ping = tokio::time::interval(WS_PING_INTERVAL);
        ping.tick().await; // first tick is immediate; skip it
        // Wait briefly for the first frame so `hello` carries real stream dims.
        let first = tokio::time::timeout(Duration::from_secs(3), frames_rx.recv()).await;
        let (sw, sh) = match &first {
            Ok(Ok(f)) => (f.width, f.height),
            _ => (0, 0),
        };
        let hello = ServerMessage::Hello {
            version: 1,
            name: "open-deck-server".into(),
            scope: auth.scope.as_str().into(),
            desktop_width: sender_state.monitor.width,
            desktop_height: sender_state.monitor.height,
            stream_width: sw,
            stream_height: sh,
            fps: sender_state.fps,
            max_fps: sender_state.fps,
        };
        if let Ok(text) = serde_json::to_string(&hello)
            && sink.send(Message::Text(text.into())).await.is_err()
        {
            return;
        }
        if let Ok(Ok(f)) = first
            && sink
                .send(Message::Binary(f.jpeg.to_vec().into()))
                .await
                .is_err()
        {
            return;
        }
        loop {
            tokio::select! {
                biased;
                _ = ping.tick() => {
                    if sink.send(Message::Ping(Vec::new().into())).await.is_err() { break; }
                }
                out = out_rx.recv() => {
                    match out {
                        Some(Outbound::Json(text)) => {
                            if sink.send(Message::Text(text.into())).await.is_err() { break; }
                        }
                        None => break,
                    }
                }
                frame = frames_rx.recv() => {
                    match frame {
                        Ok(f) => {
                            if sink.send(Message::Binary(f.jpeg.to_vec().into())).await.is_err() { break; }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                stats = stats_rx.recv() => {
                    match stats {
                        Ok(m) => {
                            if let Ok(text) = serde_json::to_string(&m)
                                && sink.send(Message::Text(text.into())).await.is_err() { break; }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => {}
                    }
                }
            }
        }
    });

    // Receiver loop: client text frames → registry / input thread / replies.
    loop {
        tokio::select! {
            biased;
            _ = &mut kick_rx => {
                info!(id, "device disconnected by admin");
                break;
            }
            msg = tokio::time::timeout(WS_IDLE_TIMEOUT, stream.next()) => {
                let msg = match msg {
                    Ok(m) => m,
                    Err(_) => {
                        info!(id, "ws idle timeout");
                        break;
                    }
                };
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<ClientMessage>(&text) {
                            Ok(ClientMessage::Ping) => {
                                if let Ok(pong) = serde_json::to_string(&ServerMessage::Pong) {
                                    let _ = out_tx.send(Outbound::Json(pong));
                                }
                            }
                            Ok(ClientMessage::RunAction { name }) => {
                                if let Err(e) = state.actions.run(&name, &state.input_tx) {
                                    warn!("action '{name}' failed: {e:#}");
                                }
                            }
                            Ok(m) => {
                                if view_only && m.requires_full_scope() {
                                    if let Ok(text) = serde_json::to_string(
                                        &ServerMessage::Error {
                                            message: "view-only token: input is disabled"
                                                .into(),
                                        },
                                    ) {
                                        let _ = out_tx.send(Outbound::Json(text));
                                    }
                                    continue;
                                }
                                if let ClientMessage::Hello { name: Some(n), .. } = &m {
                                    let mut devices = state.devices.lock().unwrap();
                                    if let Some(d) = devices.get_mut(&id) {
                                        d.name = n.clone();
                                    }
                                }
                                if state.input_tx.send(m).is_err() {
                                    warn!("input thread gone");
                                    break;
                                }
                            }
                            Err(e) => {
                                warn!("bad client message: {e}");
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(e)) => {
                        warn!("ws error: {e}");
                        break;
                    }
                }
            }
        }
    }

    sender.abort();
    info!("client disconnected");
}

struct ClientGuard(Arc<AtomicUsize>);

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct DeviceGuard {
    devices: Arc<Mutex<HashMap<u64, Device>>>,
    id: u64,
}

impl Drop for DeviceGuard {
    fn drop(&mut self) {
        self.devices.lock().unwrap().remove(&self.id);
    }
}

/// SHA-256 fingerprint of the TLS cert, colon-separated hex — clients that
/// pin the cert (native wss) can compare against this.
fn tls_fingerprint(cert_der: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(cert_der)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":")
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
