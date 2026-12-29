//! Pairing-token authentication for the HTTP/WebSocket API.
//!
//! Every API endpoint requires the pairing token — either as the `token`
//! query parameter (what the packages/apps/cross/tauri/mobile clients use) or the
//! `X-OpenDeck-Token` header (used by the desktop companions). Only the
//! static web UI, `/health` and `/opendeck-cert.cer` are public.
//!
//! Failed attempts are throttled per client IP: after `MAX_FAILURES`
//! failures inside `WINDOW` the IP is rejected with 429 until the window
//! slides forward.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use http::Method;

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

/// Endpoints a `view`-scoped token may reach: the screen stream itself and
/// the lightweight status poll. Everything else needs `full`.
pub fn view_allowed(method: &Method, path: &str) -> bool {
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
