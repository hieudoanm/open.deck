//! Interactive terminal UI for `open-deck-server --tui`.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::{execute, terminal};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Terminal;
use tokio::sync::{broadcast, mpsc};
use tracing_subscriber::fmt::MakeWriter;

use crate::actions::ActionInfo;
use crate::capture::{CaptureStats, MonitorInfo};
use crate::protocol::ServerMessage;
use crate::{now_unix, AppState};

const LOG_LIMIT: usize = 200;

pub struct TuiContext {
    pub state: Arc<AppState>,
    pub addr: SocketAddr,
    pub monitor: MonitorInfo,
    pub fps: u32,
    pub quality: u8,
    pub max_width: u32,
    pub lan_ip: Option<String>,
    pub capture_stats: Arc<CaptureStats>,
    pub log_rx: mpsc::UnboundedReceiver<String>,
    pub started: Instant,
    pub shutdown: Arc<AtomicBool>,
}

pub fn log_channel() -> (LogTap, mpsc::UnboundedReceiver<String>) {
    let (tx, rx) = mpsc::unbounded_channel();
    (LogTap { tx }, rx)
}

#[derive(Clone)]
pub struct LogTap {
    tx: mpsc::UnboundedSender<String>,
}

impl<'a> MakeWriter<'a> for LogTap {
    type Writer = LogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        LogWriter {
            tx: self.tx.clone(),
            pending: Vec::new(),
        }
    }
}

pub struct LogWriter {
    tx: mpsc::UnboundedSender<String>,
    pending: Vec<u8>,
}

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(buf);
        while let Some(pos) = self.pending.iter().position(|b| *b == b'\n') {
            let line = self.pending.drain(..=pos).collect::<Vec<_>>();
            let text = String::from_utf8_lossy(&line).trim_end().to_string();
            if !text.is_empty() {
                let _ = self.tx.send(text);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for LogWriter {
    fn drop(&mut self) {
        if !self.pending.is_empty() {
            let text = String::from_utf8_lossy(&self.pending)
                .trim_end()
                .to_string();
            if !text.is_empty() {
                let _ = self.tx.send(text);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Devices,
    Actions,
    Logs,
}

impl Tab {
    fn index(self) -> usize {
        self as usize
    }

    fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Devices => "Devices",
            Tab::Actions => "Actions",
            Tab::Logs => "Logs",
        }
    }
}

const TABS: [Tab; 4] = [Tab::Overview, Tab::Devices, Tab::Actions, Tab::Logs];

#[derive(Default)]
struct StatsView {
    cpu_percent: f32,
    mem_used: u64,
    mem_total: u64,
    swap_used: u64,
    swap_total: u64,
    disk_used: u64,
    disk_total: u64,
    net_rx_rate: u64,
    net_tx_rate: u64,
    uptime_secs: u64,
    battery_percent: Option<f32>,
    battery_state: Option<String>,
    memory_pressure: Option<f32>,
}

impl StatsView {
    fn from_message(msg: ServerMessage) -> Option<Self> {
        match msg {
            ServerMessage::Stats {
                cpu_percent,
                mem_used,
                mem_total,
                swap_used,
                swap_total,
                disk_used,
                disk_total,
                net_rx_rate,
                net_tx_rate,
                net_interfaces: _,
                uptime_secs,
                battery_percent,
                battery_state,
                memory_pressure,
            } => Some(Self {
                cpu_percent,
                mem_used,
                mem_total,
                swap_used,
                swap_total,
                disk_used,
                disk_total,
                net_rx_rate,
                net_tx_rate,
                uptime_secs,
                battery_percent,
                battery_state,
                memory_pressure,
            }),
            _ => None,
        }
    }
}

struct App {
    ctx: TuiContext,
    stats_rx: broadcast::Receiver<ServerMessage>,
    tab: Tab,
    device_sel: usize,
    action_sel: usize,
    actions: Vec<ActionInfo>,
    stats: Option<StatsView>,
    logs: VecDeque<String>,
    notice: Option<String>,
    quit: bool,
    frame_rate: f64,
    byte_rate: f64,
    last_frames: u64,
    last_bytes: u64,
    last_rate_at: Instant,
}

impl App {
    fn new(ctx: TuiContext) -> Self {
        let stats_rx = ctx.state.stats.subscribe();
        let actions = ctx.state.actions.list();
        Self {
            ctx,
            stats_rx,
            tab: Tab::Overview,
            device_sel: 0,
            action_sel: 0,
            actions,
            stats: None,
            logs: VecDeque::with_capacity(LOG_LIMIT),
            notice: None,
            quit: false,
            frame_rate: 0.0,
            byte_rate: 0.0,
            last_frames: 0,
            last_bytes: 0,
            last_rate_at: Instant::now(),
        }
    }

    fn tick(&mut self) {
        while let Ok(msg) = self.stats_rx.try_recv() {
            if let Some(stats) = StatsView::from_message(msg) {
                self.stats = Some(stats);
            }
        }
        while let Ok(line) = self.ctx.log_rx.try_recv() {
            if self.logs.len() == LOG_LIMIT {
                self.logs.pop_front();
            }
            self.logs.push_back(line);
        }
        let device_len = self.device_ids().len();
        if device_len == 0 {
            self.device_sel = 0;
        } else if self.device_sel >= device_len {
            self.device_sel = device_len - 1;
        }
        if self.actions.is_empty() {
            self.action_sel = 0;
        } else if self.action_sel >= self.actions.len() {
            self.action_sel = self.actions.len() - 1;
        }

        let caps = &self.ctx.capture_stats;
        let frames = caps.frames.load(Ordering::Relaxed);
        let bytes = caps.bytes.load(Ordering::Relaxed);
        let elapsed = self.last_rate_at.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let secs = elapsed.as_secs_f64().max(0.001);
            self.frame_rate = frames.saturating_sub(self.last_frames) as f64 / secs;
            self.byte_rate = bytes.saturating_sub(self.last_bytes) as f64 / secs;
            self.last_frames = frames;
            self.last_bytes = bytes;
            self.last_rate_at = Instant::now();
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Tab => self.cycle_tab(1),
            KeyCode::BackTab => self.cycle_tab(-1),
            KeyCode::Char('1') => self.tab = Tab::Overview,
            KeyCode::Char('2') => self.tab = Tab::Devices,
            KeyCode::Char('3') => self.tab = Tab::Actions,
            KeyCode::Char('4') => self.tab = Tab::Logs,
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Enter => self.activate(),
            KeyCode::Char('d') => self.disconnect_selected(),
            _ => {}
        }
    }

    fn cycle_tab(&mut self, delta: isize) {
        let len = TABS.len() as isize;
        let next = (self.tab.index() as isize + delta).rem_euclid(len) as usize;
        self.tab = TABS[next];
    }

    fn move_selection(&mut self, delta: isize) {
        match self.tab {
            Tab::Devices => {
                let len = self.device_ids().len();
                if len > 0 {
                    self.device_sel =
                        (self.device_sel as isize + delta).rem_euclid(len as isize) as usize;
                }
            }
            Tab::Actions => {
                let len = self.actions.len();
                if len > 0 {
                    self.action_sel =
                        (self.action_sel as isize + delta).rem_euclid(len as isize) as usize;
                }
            }
            _ => {}
        }
    }

    fn activate(&mut self) {
        match self.tab {
            Tab::Devices => self.disconnect_selected(),
            Tab::Actions => self.run_selected_action(),
            _ => {}
        }
    }

    fn device_ids(&self) -> Vec<u64> {
        let devices = self.ctx.state.devices.lock().unwrap();
        let mut ids = devices.keys().copied().collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    }

    fn selected_device_id(&self) -> Option<u64> {
        self.device_ids().get(self.device_sel).copied()
    }

    fn disconnect_selected(&mut self) {
        if self.tab != Tab::Devices {
            return;
        }
        let Some(id) = self.selected_device_id() else {
            return;
        };
        let kick = {
            let mut devices = self.ctx.state.devices.lock().unwrap();
            devices.remove(&id).map(|d| d.kick)
        };
        if let Some(kick) = kick {
            let _ = kick.send(());
            self.notice = Some(format!("disconnect requested for device {id}"));
        }
    }

    fn run_selected_action(&mut self) {
        if self.tab != Tab::Actions {
            return;
        }
        let Some(action) = self.actions.get(self.action_sel) else {
            return;
        };
        let name = action.name.clone();
        match self.ctx.state.actions.run(&name, &self.ctx.state.input_tx) {
            Ok(()) => self.notice = Some(format!("ran action '{name}'")),
            Err(e) => self.notice = Some(format!("action '{name}' failed: {e:#}")),
        }
    }

    fn render(&mut self, frame: &mut ratatui::Frame) {
        let area = frame.area();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(6),
                Constraint::Length(2),
            ])
            .split(area);

        self.render_header(chunks[0], frame);
        match self.tab {
            Tab::Overview => self.render_overview(chunks[1], frame),
            Tab::Devices => self.render_devices(chunks[1], frame),
            Tab::Actions => self.render_actions(chunks[1], frame),
            Tab::Logs => self.render_logs(chunks[1], frame),
        }
        self.render_footer(chunks[2], frame);
    }

    fn render_header(&self, area: Rect, frame: &mut ratatui::Frame) {
        let active = Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD);
        let inactive = Style::default().fg(Color::Gray);
        let tabs = TABS
            .iter()
            .map(|tab| {
                Span::styled(
                    format!(" {} ", tab.label()),
                    if *tab == self.tab { active } else { inactive },
                )
            })
            .collect::<Vec<_>>();
        let widget = Paragraph::new(Line::from(tabs)).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" OpenDeck Server "),
        );
        frame.render_widget(widget, area);
    }

    fn render_overview(&self, area: Rect, frame: &mut ratatui::Frame) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
            .split(area);
        let left = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(14), Constraint::Min(0)])
            .split(cols[0]);

        render_text_block("Server", &self.server_lines(), left[0], frame);
        render_text_block("Devices", &self.device_summary_lines(8), left[1], frame);
        render_text_block("Host", &self.host_lines(), cols[1], frame);
    }

    fn web_host(&self) -> Option<String> {
        let ip = self.ctx.addr.ip();
        if ip.is_unspecified() {
            self.ctx.lan_ip.clone()
        } else {
            Some(ip.to_string())
        }
    }

    fn display_host(&self) -> String {
        let ip = self.ctx.addr.ip();
        if ip.is_unspecified() {
            self.ctx
                .lan_ip
                .clone()
                .unwrap_or_else(|| "<this-pc>".to_string())
        } else {
            ip.to_string()
        }
    }

    fn server_lines(&self) -> Vec<String> {
        let state = &self.ctx.state;
        let clients = state.clients.load(Ordering::Relaxed);
        let devices = state.devices.lock().unwrap().len();
        let host = self.display_host();
        let frame_w = self.ctx.capture_stats.width.load(Ordering::Relaxed);
        let frame_h = self.ctx.capture_stats.height.load(Ordering::Relaxed);
        let frame_size = if frame_w > 0 && frame_h > 0 {
            format!("{frame_w}x{frame_h}")
        } else {
            "idle".to_string()
        };
        let mut lines = vec![
            format!("Bind          {}", self.ctx.addr),
            format!("Pairing token {}", state.token),
            format!(
                "WebSocket     ws://{}:{}/ws?token={}",
                host,
                self.ctx.addr.port(),
                state.token
            ),
            format!(
                "Monitor       {}x{} native",
                self.ctx.monitor.width, self.ctx.monitor.height
            ),
            format!(
                "Stream        {}fps target, q{} JPEG",
                self.ctx.fps, self.ctx.quality
            ),
            format!("Max width     {}px", self.ctx.max_width),
            format!("Frame size    {frame_size}"),
            format!(
                "Capture       {:.1} fps, {}",
                self.frame_rate,
                bytes_human(self.byte_rate as u64)
            ),
            format!("Clients       {clients} connected / {devices} tracked"),
            format!("Actions       {} loaded", self.actions.len()),
            format!(
                "Uptime        {}",
                duration_human(self.ctx.started.elapsed().as_secs())
            ),
        ];
        if let Some(ip) = self.web_host() {
            lines.push(format!(
                "Web UI        http://{ip}:{}/?host={ip}&port={}&token={}",
                self.ctx.addr.port(),
                self.ctx.addr.port(),
                state.token
            ));
        }
        lines
    }

    fn device_summary_lines(&self, limit: usize) -> Vec<String> {
        let devices = self.ctx.state.devices.lock().unwrap();
        let mut devices = devices.values().collect::<Vec<_>>();
        devices.sort_by_key(|d| d.id);
        if devices.is_empty() {
            return vec!["No devices connected.".to_string()];
        }
        devices
            .iter()
            .take(limit)
            .map(|d| {
                let name = if d.name.is_empty() {
                    "unnamed".to_string()
                } else {
                    d.name.clone()
                };
                format!(
                    "#{:<3} {:<18} {}",
                    d.id,
                    clip(&name, 18),
                    duration_human(now_unix().saturating_sub(d.connected_at))
                )
            })
            .collect()
    }

    fn host_lines(&self) -> Vec<String> {
        let Some(stats) = &self.stats else {
            return vec!["Waiting for first stats sample…".to_string()];
        };
        let mut lines = vec![
            format!("CPU           {:.1}%", stats.cpu_percent),
            format!(
                "Memory        {} / {} ({:.0}%)",
                bytes_human(stats.mem_used),
                bytes_human(stats.mem_total),
                percent(stats.mem_used, stats.mem_total)
            ),
        ];
        if stats.swap_total > 0 {
            lines.push(format!(
                "Swap          {} / {}",
                bytes_human(stats.swap_used),
                bytes_human(stats.swap_total)
            ));
        }
        lines.extend([
            format!(
                "Disk          {} / {} ({:.0}%)",
                bytes_human(stats.disk_used),
                bytes_human(stats.disk_total),
                percent(stats.disk_used, stats.disk_total)
            ),
            format!(
                "Network       ↓ {}/s  ↑ {}/s",
                bytes_human(stats.net_rx_rate),
                bytes_human(stats.net_tx_rate)
            ),
        ]);
        if let Some(pct) = stats.battery_percent {
            let state = stats.battery_state.as_deref().unwrap_or("unknown");
            lines.push(format!("Battery       {pct:.0}% ({state})"));
        }
        if let Some(pressure) = stats.memory_pressure {
            lines.push(format!("Mem pressure  {pressure:.0}%"));
        }
        lines.push(format!(
            "System uptime {}",
            duration_human(stats.uptime_secs)
        ));
        lines
    }

    fn render_devices(&self, area: Rect, frame: &mut ratatui::Frame) {
        let devices = self.ctx.state.devices.lock().unwrap();
        let mut devices = devices.values().collect::<Vec<_>>();
        devices.sort_by_key(|d| d.id);
        let width = area.width.saturating_sub(4) as usize;
        let lines = if devices.is_empty() {
            vec![Line::from("No devices connected.")]
        } else {
            devices
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let name = if d.name.is_empty() {
                        "unnamed".to_string()
                    } else {
                        d.name.clone()
                    };
                    let text = format!(
                        "{:>4}  {:<20} {:<24} {}",
                        d.id,
                        clip(&name, 20),
                        d.addr,
                        duration_human(now_unix().saturating_sub(d.connected_at))
                    );
                    Line::from(Span::styled(
                        clip(&text, width),
                        if i == self.device_sel {
                            selected_style()
                        } else {
                            Style::default()
                        },
                    ))
                })
                .collect()
        };
        let widget = Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Devices — ↑/↓ select, Enter/d disconnect "),
        );
        frame.render_widget(widget, area);
    }

    fn render_actions(&self, area: Rect, frame: &mut ratatui::Frame) {
        let width = area.width.saturating_sub(4) as usize;
        let lines = if self.actions.is_empty() {
            vec![Line::from("No actions loaded.")]
        } else {
            self.actions
                .iter()
                .enumerate()
                .map(|(i, action)| {
                    let text = format!(
                        "{:<28} {:<7} {}",
                        clip(&action.name, 28),
                        action.kind,
                        clip(&action.detail, 60)
                    );
                    Line::from(Span::styled(
                        clip(&text, width),
                        if i == self.action_sel {
                            selected_style()
                        } else {
                            Style::default()
                        },
                    ))
                })
                .collect()
        };
        let widget = Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Actions — ↑/↓ select, Enter run "),
        );
        frame.render_widget(widget, area);
    }

    fn render_logs(&self, area: Rect, frame: &mut ratatui::Frame) {
        let width = area.width.saturating_sub(4) as usize;
        let height = area.height.saturating_sub(2) as usize;
        let start = self.logs.len().saturating_sub(height);
        let lines = self
            .logs
            .iter()
            .skip(start)
            .map(|line| Line::from(clip(line, width)))
            .collect::<Vec<_>>();
        let widget = Paragraph::new(if lines.is_empty() {
            vec![Line::from("No logs yet.")]
        } else {
            lines
        })
        .block(Block::default().borders(Borders::ALL).title(" Logs "));
        frame.render_widget(widget, area);
    }

    fn render_footer(&self, area: Rect, frame: &mut ratatui::Frame) {
        let notice = self.notice.clone().unwrap_or_default();
        let help =
            "Tab/Shift-Tab switch • 1-4 jump • ↑/↓ select • Enter activate • d disconnect • q quit";
        let widget = Paragraph::new(vec![
            Line::from(Span::styled(notice, Style::default().fg(Color::Yellow))),
            Line::from(Span::styled(help, Style::default().fg(Color::DarkGray))),
        ]);
        frame.render_widget(widget, area);
    }
}

fn selected_style() -> Style {
    Style::default()
        .bg(Color::DarkGray)
        .fg(Color::White)
        .add_modifier(Modifier::BOLD)
}

fn render_text_block(title: &str, lines: &[String], area: Rect, frame: &mut ratatui::Frame) {
    let width = area.width.saturating_sub(4) as usize;
    let text = lines
        .iter()
        .map(|line| Line::from(clip(line, width)))
        .collect::<Vec<_>>();
    let widget = Paragraph::new(text).block(
        Block::default()
            .borders(Borders::ALL)
            .title(title.to_string()),
    );
    frame.render_widget(widget, area);
}

fn clip(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    text.chars().take(width).collect()
}

fn percent(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        used as f32 * 100.0 / total as f32
    }
}

fn bytes_human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn duration_human(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{minutes:02}:{seconds:02}")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode().context("enable terminal raw mode")?;
        execute!(io::stdout(), terminal::EnterAlternateScreen).context("enter alternate screen")?;
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(io::stdout(), terminal::LeaveAlternateScreen);
    }
}

pub fn run(ctx: TuiContext) -> Result<()> {
    let _guard = TerminalGuard::enter()?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend).context("initialize terminal")?;
    let mut app = App::new(ctx);

    loop {
        if app.ctx.shutdown.load(Ordering::Relaxed) {
            break;
        }
        app.tick();
        terminal
            .draw(|frame| app.render(frame))
            .context("draw terminal UI")?;
        if !event::poll(Duration::from_millis(100)).context("poll terminal events")? {
            continue;
        }
        match event::read().context("read terminal event")? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                app.handle_key(key);
                if app.quit {
                    break;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
