//! Wire protocol shared between open-deck-server and the mobile clients.
//! See crates/open-deck-server/README.md for the human-readable spec.

use serde::{Deserialize, Serialize};

/// Info sent as the first text frame after the WebSocket upgrade.
#[allow(dead_code)] // `Error` is part of the protocol surface for future use
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Hello {
        version: u32,
        name: String,
        /// Permission scope of the token this client authenticated with:
        /// "full" or "view". View clients must not send input messages.
        scope: String,
        /// Native resolution of the captured monitor.
        desktop_width: u32,
        desktop_height: u32,
        /// Resolution of the JPEG frames actually streamed.
        stream_width: u32,
        stream_height: u32,
        fps: u32,
        max_fps: u32,
    },
    Pong,
    /// Periodic host stats (~2s cadence), so clients can show desktop metrics.
    /// Boxed: the payload is large relative to the other variants.
    Stats(Box<StatsPayload>),
    Error {
        message: String,
    },
}

/// Host metrics carried by `ServerMessage::Stats` (serialized inline under
/// `"type":"stats"`).
#[derive(Debug, Clone, Serialize)]
pub struct StatsPayload {
    pub cpu_percent: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    /// Bytes/sec, computed server-side from counter deltas.
    pub net_rx_rate: u64,
    pub net_tx_rate: u64,
    /// Per-interface byte rates (loopback included; clients filter).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub net_interfaces: Vec<NetInterface>,
    pub uptime_secs: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_percent: Option<f32>,
    /// "charging" | "discharging" | "full" | "ac" | "battery" | "unknown"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_state: Option<String>,
    /// Memory pressure 0-100 (higher = more pressure). macOS:
    /// 100 - kern.memorystatus_level; Linux: /proc/pressure/memory avg10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_pressure: Option<f32>,
    /// Host model identifier (macOS `hw.model`, Linux DMI product name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_model: Option<String>,
    /// CPU brand string (e.g. "Apple M4", "AMD Ryzen 9").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_brand: Option<String>,
    /// Physical CPU core count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_cores: Option<u32>,
    /// Logical CPU core count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logical_cores: Option<u32>,
    /// Load averages over 1/5/15 minutes (Unix hosts only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_avg_1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_avg_5: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_avg_15: Option<f64>,
    /// Memory breakdown in bytes; availability is platform-dependent.
    /// macOS via `vm_stat`, Linux via `/proc/meminfo`, unavailable on
    /// Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_active: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_wired: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_compressed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_cached: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_inactive: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_free: Option<u64>,
    /// Bytes available to unprivileged users (macOS uses
    /// `statfs.f_bavail`; purgeable bytes excluded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_free: Option<u64>,
    /// Bytes the OS can reclaim on demand (APFS purgeable space on
    /// macOS; unavailable elsewhere).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_purgeable: Option<u64>,
}

/// Per-network-interface throughput sample inside `Stats`.
#[derive(Debug, Clone, Serialize)]
pub struct NetInterface {
    pub name: String,
    pub rx_rate: u64,
    pub tx_rate: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonState {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyState {
    Down,
    Up,
    Press,
}

/// One text frame from a client.
#[allow(dead_code)] // `version` is reserved for future protocol negotiation
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        name: Option<String>,
        version: Option<u32>,
    },
    /// Absolute desktop pixel coordinates.
    MouseMove {
        x: i32,
        y: i32,
    },
    MouseButton {
        button: MouseButton,
        state: ButtonState,
    },
    /// Scroll ticks. Positive `dy` scrolls down, positive `dx` scrolls right.
    Scroll {
        dx: i32,
        dy: i32,
    },
    /// `key` is a single char, a key name ("Return", "F5", "ArrowUp", ...),
    /// or a chord like "Control+S" (only meaningful with state "press").
    Key {
        key: String,
        state: KeyState,
    },
    /// Type a literal string via the OS text-input path.
    Text {
        text: String,
    },
    /// Trigger a named server-side action (see `GET /actions`).
    RunAction {
        name: String,
    },
    Ping,
}

impl ClientMessage {
    /// True for messages that act on the host (input injection or running
    /// server-side actions). `view`-scoped tokens may not send these.
    pub fn requires_full_scope(&self) -> bool {
        matches!(
            self,
            ClientMessage::MouseMove { .. }
                | ClientMessage::MouseButton { .. }
                | ClientMessage::Scroll { .. }
                | ClientMessage::Key { .. }
                | ClientMessage::Text { .. }
                | ClientMessage::RunAction { .. }
        )
    }
}

/// A single encoded screen frame shared with all connected clients.
#[derive(Debug, Clone)]
pub struct Frame {
    pub jpeg: std::sync::Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
}
