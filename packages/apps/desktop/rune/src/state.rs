use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use rune::{AppHandle, Pixels, TextEdit};
use tokio::sync::mpsc::UnboundedSender;

use crate::types::{
    ActionInfo, AppEntry, ClipboardEntry, ControlsResponse, DeviceInfo, DnsResult, HelloMsg,
    IpResponse, PortEntry, StatsMsg, StatusMsg, WorkspacesResponse,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Console,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Screen,
    Overview,
    Pairing,
    Server,
    System,
    Ports,
    Apps,
    Clipboard,
    Controls,
    Workspaces,
    Ip,
    Dns,
    Bookmarks,
    Calculator,
    Converter,
    Widgets,
    Clock,
    WorldClock,
}

impl View {
    pub fn title(self) -> &'static str {
        match self {
            Self::Screen => "Screen",
            Self::Overview => "Overview",
            Self::Pairing => "Pairing",
            Self::Server => "Server",
            Self::System => "System",
            Self::Ports => "Ports",
            Self::Apps => "Apps",
            Self::Clipboard => "Clipboard",
            Self::Controls => "Controls",
            Self::Workspaces => "Workspaces",
            Self::Ip => "IP",
            Self::Dns => "DNS",
            Self::Bookmarks => "Bookmarks",
            Self::Calculator => "Calculator",
            Self::Converter => "Converter",
            Self::Widgets => "Widgets",
            Self::Clock => "Clock",
            Self::WorldClock => "World Clock",
        }
    }
}

pub struct State {
    pub screen: Screen,
    pub view: View,
    pub host: TextEdit,
    pub port: TextEdit,
    pub token: TextEdit,
    pub pairing_link: TextEdit,
    pub link_message: String,
    pub connect_error: String,
    pub connecting: bool,
    pub connected: bool,
    pub conn_id: u64,
    pub cancel: Option<Arc<AtomicBool>>,
    pub ws_tx: Option<UnboundedSender<String>>,
    pub handle: Option<AppHandle<State>>,
    pub hello: Option<HelloMsg>,
    pub stats: Option<StatsMsg>,
    pub status: Option<StatusMsg>,
    pub devices: Option<Vec<DeviceInfo>>,
    pub actions: Option<Vec<ActionInfo>>,
    pub ports: Option<Vec<PortEntry>>,
    pub apps: Option<Vec<AppEntry>>,
    pub clipboard: Option<Vec<ClipboardEntry>>,
    pub controls: Option<ControlsResponse>,
    pub workspaces: Option<WorkspacesResponse>,
    pub control_levels: HashMap<String, f32>,
    pub frame: Pixels,
    pub frame_seq: u64,
    pub frame_bytes: usize,
    pub qr: Pixels,
    pub qr_payload: String,
    pub qr_host: String,
    pub notice: String,
    pub workspace_name: TextEdit,
    pub clipboard_draft: TextEdit,
    pub ip_info: Option<IpResponse>,
    pub ip_error: String,
    pub dns_domain: TextEdit,
    pub dns_result: Option<DnsResult>,
    pub dns_error: String,
    pub port_filter: TextEdit,
    pub app_filter: TextEdit,
    pub calc_expr: TextEdit,
    pub convert_value: TextEdit,
    pub convert_category: usize,
    pub convert_from: usize,
    pub convert_to: usize,
    pub clock_tick: u64,
    pub countdown_minutes: TextEdit,
    pub countdown_end: Option<f64>,
    pub countdown_remaining: f64,
    pub timer_minutes: TextEdit,
    pub timer_end: Option<f64>,
    pub timer_remaining: f64,
    pub stopwatch_start: Option<f64>,
    pub stopwatch_accum: f64,
    pub pomodoro_end: Option<f64>,
    pub pomodoro_break: bool,
    pub clock_message: String,
    pub weather: Option<Vec<crate::widgets_net::WeatherRow>>,
    pub crypto: Option<Vec<crate::widgets_net::AssetRow>>,
    pub stocks: Option<Vec<crate::widgets_net::AssetRow>>,
    pub forex: Option<Vec<(String, f64)>>,
    pub widgets_error: String,
    pub widgets_loading: bool,
}

impl State {
    pub fn new(handle: AppHandle<State>) -> Self {
        let mut state = Self {
            screen: Screen::Connect,
            view: View::Screen,
            host: TextEdit::new(
                std::env::var("OPENDECK_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            ),
            port: TextEdit::new(std::env::var("OPENDECK_PORT").unwrap_or_else(|_| "47821".into())),
            token: TextEdit::new(std::env::var("OPENDECK_TOKEN").unwrap_or_default()),
            pairing_link: TextEdit::default(),
            link_message: String::new(),
            connect_error: String::new(),
            connecting: false,
            connected: false,
            conn_id: 0,
            cancel: None,
            ws_tx: None,
            handle: Some(handle),
            hello: None,
            stats: None,
            status: None,
            devices: None,
            actions: None,
            ports: None,
            apps: None,
            clipboard: None,
            controls: None,
            workspaces: None,
            control_levels: HashMap::new(),
            frame: Pixels::new(),
            frame_seq: 0,
            frame_bytes: 0,
            qr: Pixels::new(),
            qr_payload: String::new(),
            qr_host: String::new(),
            notice: String::new(),
            workspace_name: TextEdit::default(),
            clipboard_draft: TextEdit::default(),
            ip_info: None,
            ip_error: String::new(),
            dns_domain: TextEdit::default(),
            dns_result: None,
            dns_error: String::new(),
            port_filter: TextEdit::default(),
            app_filter: TextEdit::default(),
            calc_expr: TextEdit::default(),
            convert_value: TextEdit::new("1"),
            convert_category: 0,
            convert_from: 0,
            convert_to: 1,
            clock_tick: 0,
            countdown_minutes: TextEdit::new("25"),
            countdown_end: None,
            countdown_remaining: 0.0,
            timer_minutes: TextEdit::new("5"),
            timer_end: None,
            timer_remaining: 0.0,
            stopwatch_start: None,
            stopwatch_accum: 0.0,
            pomodoro_end: None,
            pomodoro_break: false,
            clock_message: String::new(),
            weather: None,
            crypto: None,
            stocks: None,
            forex: None,
            widgets_error: String::new(),
            widgets_loading: false,
        };
        if std::env::var_os("OPENDECK_AUTOCONNECT").is_some() {
            crate::net::connect(&mut state);
        }
        state
    }

    pub fn host_string(&self) -> String {
        let host = self.host.text.trim();
        if host.is_empty() {
            "127.0.0.1".into()
        } else {
            host.into()
        }
    }

    pub fn port_string(&self) -> String {
        let port = self.port.text.trim();
        if port.is_empty() {
            "47821".into()
        } else {
            port.into()
        }
    }

    pub fn token_string(&self) -> String {
        self.token.text.trim().into()
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}", self.host_string(), self.port_string())
    }

    pub fn ws_url(&self) -> String {
        format!(
            "ws://{}:{}/ws?token={}",
            self.host_string(),
            self.port_string(),
            url::form_urlencoded::byte_serialize(self.token_string().as_bytes())
                .collect::<String>()
        )
    }

    pub fn can_control(&self) -> bool {
        self.hello.as_ref().and_then(|hello| hello.scope.as_deref()) != Some("view")
    }

    pub fn send_json(&self, value: serde_json::Value) {
        if let Some(tx) = &self.ws_tx {
            let _ = tx.send(value.to_string());
        }
    }

    pub fn send_input_json(&self, value: serde_json::Value) {
        if self.can_control() {
            self.send_json(value);
        }
    }
}
