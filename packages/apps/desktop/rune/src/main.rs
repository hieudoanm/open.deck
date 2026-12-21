mod bookmarks;
mod net;
mod state;
mod theme;
mod types;
mod views;
mod widgets_net;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::{App, AppSpec, Cx, El, Key, KeyEvent};
use serde_json::json;
use state::{Screen, State, View};

fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Escape => Some("Escape".into()),
        Key::Backspace => Some("Backspace".into()),
        Key::Enter => Some("Return".into()),
        Key::Tab => Some("Tab".into()),
        Key::Up => Some("ArrowUp".into()),
        Key::Down => Some("ArrowDown".into()),
        Key::Left => Some("ArrowLeft".into()),
        Key::Right => Some("ArrowRight".into()),
        Key::Home => Some("Home".into()),
        Key::End => Some("End".into()),
        Key::PageUp => Some("PageUp".into()),
        Key::PageDown => Some("PageDown".into()),
        Key::Delete => Some("Delete".into()),
        Key::Insert => Some("Insert".into()),
        Key::Function(n) if (1..=12).contains(n) => Some(format!("F{n}")),
        Key::Text(text) if text.chars().count() == 1 => {
            text.chars().next().map(|c| c.to_lowercase().to_string())
        }
        _ => None,
    }
}

fn on_key(s: &mut State, ev: &KeyEvent, _: &mut rune::Tx) -> bool {
    if s.screen != Screen::Console || s.view != View::Screen || !s.connected || !s.can_control() {
        return false;
    }
    if let Key::Text(text) = &ev.key
        && text.chars().count() == 1
        && !ev.mods.ctrl
        && !ev.mods.cmd
        && !ev.mods.alt
    {
        s.send_input_json(json!({"type":"text","text":text}));
        return true;
    }
    let Some(name) = key_name(&ev.key) else {
        return false;
    };
    let mut mods = Vec::new();
    if ev.mods.ctrl {
        mods.push("Control");
    }
    if ev.mods.alt {
        mods.push("Alt");
    }
    if ev.mods.shift {
        mods.push("Shift");
    }
    if ev.mods.logo {
        mods.push("Meta");
    }
    mods.push(&name);
    s.send_input_json(json!({"type":"key","key":mods.join("+"),"state":"press"}));
    true
}

fn poll(s: &mut State, _: f64, tx: &mut rune::Tx) -> bool {
    let active = matches!(s.view, View::Clock | View::WorldClock)
        || s.countdown_end.is_some()
        || s.timer_end.is_some()
        || s.stopwatch_start.is_some()
        || s.pomodoro_end.is_some();
    if active {
        tx.wake_after(Duration::from_secs(1));
    }
    views::tools::tick_clock(s);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let changed = now != s.clock_tick;
    s.clock_tick = now;
    active && changed
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let kit = theme::linear_kit(dark);
    match s.screen {
        Screen::Connect => views::connect::view(s, &kit),
        Screen::Console => views::console::view(s, &kit),
    }
}

fn main() {
    let spec = AppSpec {
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::without_init("OpenDeck", (1180.0, 760.0), view)
    };
    let app = App::new(spec);
    let handle = app.handle();
    app.init(move || State::new(handle)).run();
}
