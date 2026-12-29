use rune::{Align, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};
use serde_json::json;

use super::common::{
    card, card_children, empty_state, fact, fmt_bytes, fmt_rate, fmt_uptime, grid2, metric_card,
    page_title, scroll_page,
};
use crate::net;
use crate::state::State;
use crate::types::{AppEntry, PortEntry};

pub fn system(s: &State, k: &Kit) -> El {
    let Some(stats) = &s.stats else {
        return scroll_page(vec![
            page_title("System", k),
            empty_state("Waiting for host stats…", k),
        ]);
    };
    let cpu = stats
        .cpu_percent
        .map(|v| format!("{v:.1}%"))
        .unwrap_or_else(|| "—".into());
    let battery = match (stats.battery_percent, stats.battery_state.as_deref()) {
        (Some(percent), Some(state)) => format!("{percent:.0}% · {state}"),
        (Some(percent), None) => format!("{percent:.0}%"),
        _ => "—".into(),
    };
    let memory_cards = grid2(vec![
        metric_card(
            "CPU",
            cpu,
            stats.cpu_brand.clone().unwrap_or_else(|| "host cpu".into()),
            k,
        ),
        metric_card(
            "Memory pressure",
            stats
                .memory_pressure
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "—".into()),
            "system pressure".into(),
            k,
        ),
    ]);
    scroll_page(vec![
        page_title("System", k),
        memory_cards,
        card_children(
            k,
            vec![
                text("Host").font(k.ty.ui_medium).color(k.c.text_base),
                fact(
                    "Model",
                    stats.host_model.clone().unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "CPU",
                    stats.cpu_brand.clone().unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Cores",
                    match (stats.physical_cores, stats.logical_cores) {
                        (Some(p), Some(l)) => format!("{p} physical · {l} logical"),
                        (Some(p), None) => format!("{p} physical"),
                        (None, Some(l)) => format!("{l} logical"),
                        _ => "—".into(),
                    },
                    k,
                ),
                fact(
                    "Load average",
                    match (stats.load_avg_1, stats.load_avg_5, stats.load_avg_15) {
                        (Some(a), Some(b), Some(c)) => format!("{a:.2} · {b:.2} · {c:.2}"),
                        _ => "—".into(),
                    },
                    k,
                ),
                fact("Uptime", fmt_uptime(stats.uptime_secs), k),
                fact("Battery", battery, k),
            ],
        ),
        card_children(
            k,
            vec![
                text("Memory").font(k.ty.ui_medium).color(k.c.text_base),
                fact(
                    "Used",
                    format!(
                        "{} / {}",
                        fmt_bytes(stats.mem_used),
                        fmt_bytes(stats.mem_total)
                    ),
                    k,
                ),
                fact(
                    "Active",
                    stats
                        .mem_active
                        .map(fmt_bytes)
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Wired",
                    stats.mem_wired.map(fmt_bytes).unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Compressed",
                    stats
                        .mem_compressed
                        .map(fmt_bytes)
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Cached",
                    stats
                        .mem_cached
                        .map(fmt_bytes)
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Swap",
                    format!(
                        "{} / {}",
                        fmt_bytes(stats.swap_used),
                        fmt_bytes(stats.swap_total)
                    ),
                    k,
                ),
            ],
        ),
        card_children(
            k,
            vec![
                text("Disk and network")
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base),
                fact(
                    "Disk",
                    format!(
                        "{} / {}",
                        fmt_bytes(stats.disk_used),
                        fmt_bytes(stats.disk_total)
                    ),
                    k,
                ),
                fact(
                    "Free",
                    stats.disk_free.map(fmt_bytes).unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Purgeable",
                    stats
                        .disk_purgeable
                        .map(fmt_bytes)
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact("Receive", fmt_rate(stats.net_rx_rate), k),
                fact("Transmit", fmt_rate(stats.net_tx_rate), k),
            ],
        ),
    ])
}

fn filter_text(edit: &rune::TextEdit) -> String {
    edit.text.trim().to_lowercase()
}

fn port_row(port: &PortEntry, k: &Kit) -> El {
    let pid = port.pid;
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            text(format!("{}:{}", port.address, port.port))
                .font(k.ty.mono)
                .color(k.c.text_base)
                .w(170.0)
                .truncate(),
        )
        .child(
            text(&port.process)
                .font(k.ty.small)
                .color(k.c.text_muted)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(format!("{} · pid {}", port.protocol, port.pid))
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .w(110.0),
        )
        .child(
            Button::new("Kill")
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State| {
                    net::post_action(s, "/ports/kill", json!({"pid":pid,"force":false}));
                })
                .build(k),
        )
}

pub fn ports(s: &State, k: &Kit) -> El {
    let filter = filter_text(&s.port_filter);
    let input = TextInput::new(&s.port_filter)
        .label("Filter ports")
        .placeholder("Filter by port, process, or address")
        .clear_button()
        .width(None)
        .on_edit(|s: &mut State| &mut s.port_filter)
        .build(k);
    let mut rows_vec = Vec::new();
    match &s.ports {
        None => rows_vec.push(empty_state("Loading ports…", k)),
        Some(ports) => {
            let mut count = 0usize;
            for port in ports.iter().filter(|p| {
                filter.is_empty()
                    || p.port.to_string().contains(&filter)
                    || p.process.to_lowercase().contains(&filter)
                    || p.address.to_lowercase().contains(&filter)
            }) {
                rows_vec.push(port_row(port, k));
                count += 1;
            }
            if count == 0 {
                rows_vec.push(empty_state("No matching listeners", k));
            }
        }
    }
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Ports", k))
            .child(el().grow(1.0))
            .child(
                Button::new("Refresh")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::refresh_once(s))
                    .build(k),
            ),
        input,
        card(k, col().w_full().gap(7.0).children(rows_vec)),
    ])
}

fn app_row(app: &AppEntry, k: &Kit) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            text(&app.name)
                .font(k.ty.small_medium)
                .color(k.c.text_base)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(format!("{:.1}%", app.cpu_percent))
                .font(k.ty.caption())
                .color(k.c.text_muted)
                .w(58.0)
                .align(Align::End),
        )
        .child(
            text(fmt_bytes(app.mem_bytes))
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .w(78.0)
                .align(Align::End),
        )
        .child(
            text(app.pid.to_string())
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .w(58.0)
                .align(Align::End),
        )
}

pub fn apps(s: &State, k: &Kit) -> El {
    let filter = filter_text(&s.app_filter);
    let input = TextInput::new(&s.app_filter)
        .label("Filter apps")
        .placeholder("Filter processes")
        .clear_button()
        .width(None)
        .on_edit(|s: &mut State| &mut s.app_filter)
        .build(k);
    let mut rows_vec = Vec::new();
    match &s.apps {
        None => rows_vec.push(empty_state("Loading processes…", k)),
        Some(apps) => {
            let mut count = 0usize;
            for app in apps
                .iter()
                .filter(|a| filter.is_empty() || a.name.to_lowercase().contains(&filter))
            {
                rows_vec.push(app_row(app, k));
                count += 1;
                if count >= 300 {
                    rows_vec.push(empty_state("Showing first 300 matches", k));
                    break;
                }
            }
            if count == 0 {
                rows_vec.push(empty_state("No matching processes", k));
            }
        }
    }
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Apps", k))
            .child(el().grow(1.0))
            .child(
                Button::new("Refresh")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::refresh_once(s))
                    .build(k),
            ),
        row().w_full().gap(6.0).children([
            text("Process")
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .grow(1.0),
            text("CPU")
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .w(58.0)
                .align(Align::End),
            text("Memory")
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .w(78.0)
                .align(Align::End),
            text("PID")
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .w(58.0)
                .align(Align::End),
        ]),
        input,
        card(k, col().w_full().gap(6.0).children(rows_vec)),
    ])
}
