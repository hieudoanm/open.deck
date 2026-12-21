#![allow(dead_code)]

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct HelloMsg {
    #[serde(default)]
    pub version: Option<u32>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    pub desktop_width: u32,
    pub desktop_height: u32,
    pub stream_width: u32,
    pub stream_height: u32,
    pub fps: u32,
    #[serde(default)]
    pub max_fps: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatsMsg {
    pub cpu_percent: Option<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    pub net_rx_rate: u64,
    pub net_tx_rate: u64,
    pub uptime_secs: u64,
    #[serde(default)]
    pub battery_percent: Option<f32>,
    #[serde(default)]
    pub battery_state: Option<String>,
    #[serde(default)]
    pub memory_pressure: Option<f32>,
    #[serde(default)]
    pub host_model: Option<String>,
    #[serde(default)]
    pub cpu_brand: Option<String>,
    #[serde(default)]
    pub physical_cores: Option<u32>,
    #[serde(default)]
    pub logical_cores: Option<u32>,
    #[serde(default)]
    pub load_avg_1: Option<f64>,
    #[serde(default)]
    pub load_avg_5: Option<f64>,
    #[serde(default)]
    pub load_avg_15: Option<f64>,
    #[serde(default)]
    pub mem_active: Option<u64>,
    #[serde(default)]
    pub mem_wired: Option<u64>,
    #[serde(default)]
    pub mem_compressed: Option<u64>,
    #[serde(default)]
    pub mem_cached: Option<u64>,
    #[serde(default)]
    pub mem_inactive: Option<u64>,
    #[serde(default)]
    pub mem_free: Option<u64>,
    #[serde(default)]
    pub disk_free: Option<u64>,
    #[serde(default)]
    pub disk_purgeable: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    Hello(HelloMsg),
    Stats(Box<StatsMsg>),
    Error {
        message: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatusMsg {
    pub clients: usize,
    pub desktop_width: u32,
    pub desktop_height: u32,
    pub fps: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceInfo {
    pub id: u64,
    pub name: String,
    pub addr: String,
    pub connected_at: u64,
    #[serde(default)]
    pub token_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActionInfo {
    pub name: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PortEntry {
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub state: String,
    pub pid: u32,
    pub process: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub mem_bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClipboardEntry {
    pub id: u64,
    pub content: String,
    pub is_url: bool,
    pub created_at: u64,
    pub copied_count: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ControlInfo {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub supported: bool,
    pub on: Option<bool>,
    pub value: Option<i64>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ControlsResponse {
    pub platform: String,
    pub controls: Vec<ControlInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NormalizedRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceWindow {
    pub id: String,
    pub app: String,
    pub title: Option<String>,
    pub screen_id: Option<String>,
    pub zone: NormalizedRect,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub windows: Vec<WorkspaceWindow>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspacesResponse {
    pub supported: bool,
    pub permission: String,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IpInfo {
    pub ip: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub country_name: String,
    #[serde(default)]
    pub country_code: String,
    #[serde(default)]
    pub postal: String,
    #[serde(default)]
    pub latitude: String,
    #[serde(default)]
    pub longitude: String,
    #[serde(default)]
    pub timezone: String,
    #[serde(default)]
    pub org: String,
    #[serde(default)]
    pub asn: String,
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IpInterface {
    pub name: String,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IpResponse {
    pub public: Option<IpInfo>,
    pub interfaces: Vec<IpInterface>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DnsResult {
    pub domain: String,
    #[serde(default)]
    pub a: Vec<String>,
    #[serde(default)]
    pub aaaa: Vec<String>,
    #[serde(default)]
    pub cname: String,
    #[serde(default)]
    pub mx: Vec<String>,
    #[serde(default)]
    pub ns: Vec<String>,
    #[serde(default)]
    pub txt: Vec<String>,
}
