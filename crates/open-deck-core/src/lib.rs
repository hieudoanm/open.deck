//! Library surface shared by OpenDeck components: the wire protocol, the
//! pairing token store, and the pure auth helpers. `open-deck-server`
//! (the binary crate) builds the HTTP/WebSocket server on top of these.

pub mod auth;
pub mod protocol;
pub mod tokens;
