//! Pairing-token store: named credentials with permission scopes.
//!
//! The bootstrap token (`--token`/`OPENSDECK_TOKEN`/generated) is always
//! present as the unrevocable "primary" token (id 0, `full` scope). Clients
//! holding a `full` token can mint additional named tokens at runtime via
//! `POST /auth/tokens` — e.g. a `view`-scoped token for a device that should
//! only watch the screen. `DELETE /auth/tokens/{id}` revokes a minted token
//! and disconnects every device authenticated with it.
//!
//! Minted tokens live in memory only: they are gone after a server restart,
//! same lifecycle as a generated primary token.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rand::distr::{Alphanumeric, SampleString};
use serde::Serialize;

use crate::auth::token_eq;

/// Id reserved for the bootstrap pairing token — it cannot be revoked.
pub const PRIMARY_TOKEN_ID: u64 = 0;

/// What a token is allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Everything: stream + input injection + all API endpoints.
    Full,
    /// Watch the screen only: WS stream (input messages rejected) plus
    /// `GET /status`. All other API paths return 403.
    View,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Full => "full",
            Scope::View => "view",
        }
    }
}

/// Resolved credential for an authenticated request/connection.
#[derive(Debug, Clone, Copy)]
pub struct AuthToken {
    pub id: u64,
    pub scope: Scope,
}

struct TokenRecord {
    name: String,
    secret: String,
    scope: Scope,
    created_at: u64,
}

/// Public view of a token for `GET /auth/tokens` — never includes the secret.
#[derive(Debug, Serialize)]
pub struct TokenInfo {
    pub id: u64,
    pub name: String,
    pub scope: Scope,
    pub created_at: u64,
    /// True for the bootstrap pairing token (cannot be revoked).
    pub primary: bool,
}

#[derive(Default)]
struct Inner {
    tokens: HashMap<u64, TokenRecord>,
    next_id: u64,
}

pub struct TokenStore {
    inner: Mutex<Inner>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_secret() -> String {
    Alphanumeric
        .sample_string(&mut rand::rng(), 24)
        .to_uppercase()
}

impl TokenStore {
    /// Seed the store with the bootstrap pairing token.
    pub fn new(primary_secret: String) -> Self {
        let store = Self {
            inner: Mutex::new(Inner {
                next_id: 1,
                ..Inner::default()
            }),
        };
        store.inner.lock().unwrap().tokens.insert(
            PRIMARY_TOKEN_ID,
            TokenRecord {
                name: "primary".into(),
                secret: primary_secret,
                scope: Scope::Full,
                created_at: now_unix(),
            },
        );
        store
    }

    /// Resolve a presented secret to its credential, constant-time per record.
    pub fn find(&self, secret: &str) -> Option<AuthToken> {
        let inner = self.inner.lock().unwrap();
        inner
            .tokens
            .iter()
            .find(|(_, rec)| token_eq(secret, &rec.secret))
            .map(|(id, rec)| AuthToken {
                id: *id,
                scope: rec.scope,
            })
    }

    /// Name of the token a device authenticated with (for `/devices`).
    pub fn name_of(&self, id: u64) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .tokens
            .get(&id)
            .map(|r| r.name.clone())
    }

    pub fn list(&self) -> Vec<TokenInfo> {
        let inner = self.inner.lock().unwrap();
        let mut infos: Vec<_> = inner
            .tokens
            .iter()
            .map(|(id, rec)| TokenInfo {
                id: *id,
                name: rec.name.clone(),
                scope: rec.scope,
                created_at: rec.created_at,
                primary: *id == PRIMARY_TOKEN_ID,
            })
            .collect();
        infos.sort_by_key(|t| t.id);
        infos
    }

    /// Mint a new named token; returns `(id, secret)` — the secret is only
    /// ever exposed here, never via `list`.
    pub fn create(&self, name: String, scope: Scope) -> (u64, String) {
        let mut inner = self.inner.lock().unwrap();
        let id = inner.next_id;
        inner.next_id += 1;
        let secret = generate_secret();
        inner.tokens.insert(
            id,
            TokenRecord {
                name,
                secret: secret.clone(),
                scope,
                created_at: now_unix(),
            },
        );
        (id, secret)
    }

    /// Revoke a minted token. Returns `None` for unknown ids and refuses the
    /// primary token (it is config, not runtime state).
    pub fn revoke(&self, id: u64) -> Option<()> {
        if id == PRIMARY_TOKEN_ID {
            return None;
        }
        self.inner.lock().unwrap().tokens.remove(&id).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_cannot_be_revoked() {
        let store = TokenStore::new("primary-secret".into());
        assert!(store.find("primary-secret").is_some());
        assert!(store.revoke(PRIMARY_TOKEN_ID).is_none());
        assert!(store.find("primary-secret").is_some());
    }

    #[test]
    fn mint_find_revoke() {
        let store = TokenStore::new("primary-secret".into());
        let (id, secret) = store.create("guest".into(), Scope::View);
        assert_ne!(id, PRIMARY_TOKEN_ID);
        let auth = store.find(&secret).unwrap();
        assert_eq!(auth.id, id);
        assert_eq!(auth.scope, Scope::View);
        assert!(store.revoke(id).is_some());
        assert!(store.find(&secret).is_none());
    }

    #[test]
    fn list_hides_secrets() {
        let store = TokenStore::new("primary-secret".into());
        store.create("tv".into(), Scope::View);
        let infos = store.list();
        assert_eq!(infos.len(), 2);
        assert!(infos.iter().all(|t| !format!("{t:?}").contains("secret")));
    }
}
