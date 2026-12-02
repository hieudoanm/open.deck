//! Integration tests for pairing-token auth: the `TokenStore` credential
//! lifecycle, constant-time comparison, protected-path classification, and
//! the `view` scope's endpoint allowlist.

use axum::http::Method;
use open_deck_server::auth::{is_protected_path, token_eq, view_allowed};
use open_deck_server::tokens::{PRIMARY_TOKEN_ID, Scope, TokenStore};

#[test]
fn primary_token_roundtrip() {
    let store = TokenStore::new("bootstrap-secret".into());
    let auth = store
        .find("bootstrap-secret")
        .expect("primary must resolve");
    assert_eq!(auth.id, PRIMARY_TOKEN_ID);
    assert_eq!(auth.scope, Scope::Full);
    assert!(store.find("wrong-secret").is_none());
    assert!(store.find("").is_none());
}

#[test]
fn minted_tokens_resolve_with_their_scope() {
    let store = TokenStore::new("bootstrap-secret".into());
    let (view_id, view_secret) = store.create("guest-tv".into(), Scope::View);
    let (full_id, full_secret) = store.create("admin".into(), Scope::Full);

    let view = store.find(&view_secret).unwrap();
    assert_eq!(view.id, view_id);
    assert_eq!(view.scope, Scope::View);

    let full = store.find(&full_secret).unwrap();
    assert_eq!(full.id, full_id);
    assert_eq!(full.scope, Scope::Full);

    // Minted secrets are 24-char uppercase alphanumeric and unique.
    assert_eq!(view_secret.len(), 24);
    assert_ne!(view_secret, full_secret);
}

#[test]
fn revoke_removes_minted_token_but_not_primary() {
    let store = TokenStore::new("bootstrap-secret".into());
    let (id, secret) = store.create("temp".into(), Scope::View);
    assert!(store.revoke(id).is_some());
    assert!(store.find(&secret).is_none());
    // Revoking twice / unknown ids is a no-op.
    assert!(store.revoke(id).is_none());
    assert!(store.revoke(999).is_none());
    // The bootstrap token is config, not runtime state.
    assert!(store.revoke(PRIMARY_TOKEN_ID).is_none());
    assert!(store.find("bootstrap-secret").is_some());
}

#[test]
fn token_listing_never_exposes_secrets() {
    let store = TokenStore::new("bootstrap-secret".into());
    let (_, secret) = store.create("kiosk".into(), Scope::View);
    for info in store.list() {
        let rendered = serde_json::to_string(&info).unwrap();
        assert!(!rendered.contains(&secret));
        assert!(!rendered.contains("bootstrap-secret"));
    }
    let primary = store
        .list()
        .into_iter()
        .find(|t| t.id == PRIMARY_TOKEN_ID)
        .unwrap();
    assert!(primary.primary);
}

#[test]
fn constant_time_compare_semantics() {
    assert!(token_eq("s3cret", "s3cret"));
    assert!(!token_eq("s3creT", "s3cret"));
    assert!(!token_eq("s3cret-extra", "s3cret"));
    assert!(!token_eq("", "s3cret"));
}

#[test]
fn protected_paths_cover_the_api_surface() {
    for path in [
        "/ws",
        "/status",
        "/auth/tokens",
        "/devices/1/disconnect",
        "/net/ip",
        "/system/disk",
    ] {
        assert!(is_protected_path(path), "{path} must be protected");
    }
    for path in ["/", "/health", "/opendeck-cert.cer", "/assets/app.js"] {
        assert!(!is_protected_path(path), "{path} must stay public");
    }
}

#[test]
fn view_scope_only_reaches_ws_and_status() {
    assert!(view_allowed(&Method::GET, "/ws"));
    assert!(view_allowed(&Method::GET, "/status"));
    // Same paths with other methods, and everything else, need `full`.
    assert!(!view_allowed(&Method::POST, "/status"));
    assert!(!view_allowed(&Method::GET, "/devices"));
    assert!(!view_allowed(&Method::GET, "/auth/tokens"));
    assert!(!view_allowed(&Method::DELETE, "/auth/tokens/2"));
}
