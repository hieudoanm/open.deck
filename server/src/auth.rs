//! Pairing-token authentication for the HTTP/WebSocket API.
//!
//! Every API endpoint requires the pairing token — either as the `token`
//! query parameter (what the mobile/web clients use) or the
//! `X-OpenDeck-Token` header (used by the desktop companions). Only the
//! static web UI, `/health` and `/opendeck-cert.cer` are public.
//!
//! Failed attempts are throttled per client IP: after `MAX_FAILURES`
//! failures inside `WINDOW` the IP is rejected with 429 until the window
//! slides forward.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::{
    extract::{ConnectInfo, Query, Request, State},
    http::{HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::AppState;

/// Consecutive failures allowed per IP inside `WINDOW` before throttling.
const MAX_FAILURES: u32 = 10;
const WINDOW: Duration = Duration::from_secs(60);

/// `true` for API paths that require the pairing token. Everything else
/// (web UI assets, `/health`, `/opendeck-cert.cer`) stays public.
pub fn is_protected_path(path: &str) -> bool {
    matches!(
        path,
        "/ws" | "/status" | "/apps" | "/controls" | "/clipboard" | "/open"
    ) || [
        "/devices",
        "/actions",
        "/ports",
        "/workspaces",
        "/net/",
        "/system/",
        "/auth/",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
}

/// Constant-time string equality — the token is a password, so the
/// comparison must not leak prefix matches through timing.
pub fn token_eq(provided: &str, expected: &str) -> bool {
    let (a, b) = (provided.as_bytes(), expected.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Per-IP failure tracker behind `AppState::auth`.
#[derive(Default)]
pub struct AuthGate {
    failures: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl AuthGate {
    /// `true` while the IP is inside a throttled window.
    pub fn is_throttled(&self, ip: IpAddr) -> bool {
        let guard = self.failures.lock().unwrap();
        match guard.get(&ip) {
            Some((count, start)) if start.elapsed() < WINDOW => *count >= MAX_FAILURES,
            _ => false,
        }
    }

    pub fn record_failure(&self, ip: IpAddr) {
        let mut guard = self.failures.lock().unwrap();
        let entry = guard.entry(ip).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= WINDOW {
            *entry = (0, Instant::now());
        }
        entry.0 += 1;
        // Opportunistic cleanup so the map can't grow unboundedly.
        if guard.len() > 1024 {
            guard.retain(|_, (_, start)| start.elapsed() < WINDOW);
        }
    }

    pub fn clear(&self, ip: IpAddr) {
        self.failures.lock().unwrap().remove(&ip);
    }
}

/// Auth middleware: rejects unauthenticated API requests before they reach
/// a handler. CORS preflights (`OPTIONS`) pass through untouched.
///
/// `view`-scoped tokens may only reach the WebSocket stream and
/// `GET /status`; every other API path gets 403.
pub async fn gate(
    State(state): State<std::sync::Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    req: Request,
    next: Next,
) -> Response {
    if req.method() == Method::OPTIONS || !is_protected_path(req.uri().path()) {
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
            if auth.scope == crate::tokens::Scope::View
                && !view_allowed(req.method(), req.uri().path())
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

/// Endpoints a `view`-scoped token may reach: the screen stream itself and
/// the lightweight status poll. Everything else needs `full`.
fn view_allowed(method: &Method, path: &str) -> bool {
    method == Method::GET && matches!(path, "/ws" | "/status")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_paths() {
        for p in [
            "/ws",
            "/status",
            "/devices",
            "/devices/3/disconnect",
            "/actions",
            "/actions/run",
            "/ports",
            "/ports/kill",
            "/ports/scan",
            "/net/ip",
            "/net/http",
            "/system/env",
            "/system/disk",
            "/open",
            "/apps",
            "/clipboard",
            "/controls",
            "/workspaces",
            "/workspaces/abc/restore",
            "/auth/tokens",
            "/auth/tokens/3",
        ] {
            assert!(is_protected_path(p), "{p} should be protected");
        }
    }

    #[test]
    fn public_paths() {
        for p in [
            "/",
            "/index.html",
            "/assets/index-abc123.js",
            "/icons/icon-192.png",
            "/manifest.webmanifest",
            "/health",
            "/opendeck-cert.cer",
            "/favicon.ico",
            "/some/spa/route",
        ] {
            assert!(!is_protected_path(p), "{p} should be public");
        }
    }

    #[test]
    fn token_eq_cases() {
        assert!(token_eq("abc123", "abc123"));
        assert!(!token_eq("abc124", "abc123"));
        assert!(!token_eq("abc12", "abc123"));
        assert!(!token_eq("", "abc123"));
        assert!(token_eq("", ""));
    }

    #[test]
    fn throttle_window() {
        let gate = AuthGate::default();
        let ip: IpAddr = "192.0.2.1".parse().unwrap();
        assert!(!gate.is_throttled(ip));
        for _ in 0..MAX_FAILURES {
            gate.record_failure(ip);
        }
        assert!(gate.is_throttled(ip));
        gate.clear(ip);
        assert!(!gate.is_throttled(ip));
    }
}
