use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::json;

use super::common::{
    card, card_children, empty_state, fact, fmt_bytes, fmt_rate, fmt_uptime, grid2, metric_card,
    page_title, scroll_page,
};
use crate::net;
use crate::state::State;

fn metrics(s: &State, k: &Kit) -> El {
    let stats = s.stats.as_ref();
    let cpu = stats
        .and_then(|v| v.cpu_percent)
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "—".into());
    let memory = stats
        .map(|v| format!("{} / {}", fmt_bytes(v.mem_used), fmt_bytes(v.mem_total)))
        .unwrap_or_else(|| "—".into());
    let disk = stats
        .map(|v| format!("{} / {}", fmt_bytes(v.disk_used), fmt_bytes(v.disk_total)))
        .unwrap_or_else(|| "—".into());
    let network = stats
        .map(|v| {
            format!(
                "↓ {} · ↑ {}",
                fmt_rate(v.net_rx_rate),
                fmt_rate(v.net_tx_rate)
            )
        })
        .unwrap_or_else(|| "—".into());
    let mem_detail = stats
        .and_then(|v| v.memory_pressure)
        .map(|v| format!("pressure {v:.0}%"))
        .unwrap_or_else(|| "host memory".into());
    let cpu_detail = stats
        .and_then(|v| v.cpu_brand.clone())
        .unwrap_or_else(|| "host cpu".into());
    col().w_full().gap(10.0).children([
        grid2(vec![
            metric_card("CPU", cpu, cpu_detail, k),
            metric_card("Memory", memory, mem_detail, k),
        ]),
        grid2(vec![
            metric_card("Disk", disk, "primary volume".into(), k),
            metric_card("Network", network, "host throughput".into(), k),
        ]),
    ])
}

fn devices(s: &State, k: &Kit) -> El {
    let mut rows_vec = Vec::new();
    match &s.devices {
        None => rows_vec.push(empty_state("Loading devices…", k)),
        Some(devices) if devices.is_empty() => {
            rows_vec.push(empty_state("No connected devices", k))
        }
        Some(devices) => {
            for device in devices {
                let id = device.id;
                rows_vec.push(
                    row()
                        .w_full()
                        .items_center()
                        .gap(8.0)
                        .child(
                            col().grow(1.0).gap(2.0).children([
                                text(&device.name).font(k.ty.ui_medium).color(k.c.text_base),
                                text(format!("{} · {}", device.addr, device.token_name))
                                    .font(k.ty.caption())
                                    .color(k.c.text_faint)
                                    .truncate(),
                            ]),
                        )
                        .child(
                            Button::new("Disconnect")
                                .variant(ButtonVariant::GhostMuted)
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State| {
                                    net::post_action(
                                        s,
                                        format!("/devices/{id}/disconnect"),
                                        json!({}),
                                    );
                                })
                                .build(k),
                        ),
                );
            }
        }
    }
    card(
        k,
        col()
            .w_full()
            .gap(8.0)
            .child(text("Devices").font(k.ty.ui_medium).color(k.c.text_base))
            .child(col().w_full().gap(6.0).children(rows_vec)),
    )
}

fn actions(s: &State, k: &Kit) -> El {
    let mut rows_vec = Vec::new();
    match &s.actions {
        None => rows_vec.push(empty_state("Loading actions…", k)),
        Some(actions) if actions.is_empty() => rows_vec.push(empty_state("No server actions", k)),
        Some(actions) => {
            for action in actions {
                let name = action.name.clone();
                rows_vec.push(
                    row()
                        .w_full()
                        .items_center()
                        .gap(8.0)
                        .child(
                            col().grow(1.0).gap(2.0).children([
                                text(&action.name).font(k.ty.ui_medium).color(k.c.text_base),
                                text(format!("{} · {}", action.kind, action.detail))
                                    .font(k.ty.caption())
                                    .color(k.c.text_faint)
                                    .truncate(),
                            ]),
                        )
                        .child(
                            Button::new("Run")
                                .control_size(ControlSize::Small)
                                .on_press(move |s: &mut State| {
                                    net::post_action(s, "/actions/run", json!({"name":name}));
                                })
                                .build(k),
                        ),
                );
            }
        }
    }
    card(
        k,
        col()
            .w_full()
            .gap(8.0)
            .child(
                text("Quick actions")
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base),
            )
            .child(col().w_full().gap(6.0).children(rows_vec)),
    )
}

pub fn view(s: &State, k: &Kit) -> El {
    let hello = s.hello.as_ref();
    let status = s.status.as_ref();
    let stats = s.stats.as_ref();
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Overview", k))
            .child(rune::el().grow(1.0))
            .child(
                Button::new("Refresh")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::refresh_once(s))
                    .build(k),
            ),
        metrics(s, k),
        card_children(
            k,
            vec![
                text("Connection").font(k.ty.ui_medium).color(k.c.text_base),
                fact(
                    "Host",
                    format!("{}:{}", s.host_string(), s.port_string()),
                    k,
                ),
                fact(
                    "Desktop",
                    hello
                        .map(|h| format!("{}×{}", h.desktop_width, h.desktop_height))
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Stream",
                    hello
                        .map(|h| format!("{}×{} @ {} fps", h.stream_width, h.stream_height, h.fps))
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Clients",
                    status
                        .map(|v| v.clients.to_string())
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
                fact(
                    "Uptime",
                    stats
                        .map(|v| fmt_uptime(v.uptime_secs))
                        .unwrap_or_else(|| "—".into()),
                    k,
                ),
            ],
        ),
        devices(s, k),
        actions(s, k),
        super::common::notice_bar(&s.notice, k),
    ])
}
