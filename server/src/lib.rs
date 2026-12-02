//! Library surface of `open-deck-server`: the wire protocol, the pairing
//! token store, and the pure auth helpers. The binary (`src/main.rs`)
//! re-uses these modules and adds the HTTP/WebSocket server on top.

pub mod auth;
pub mod protocol;
pub mod tokens;
