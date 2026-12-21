use std::time::{SystemTime, UNIX_EPOCH};

use rune::{Align, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Slider, TextInput};
use serde_json::json;

use super::common::{card, card_children, empty_state, fact, page_title, scroll_page};
use crate::net;
use crate::state::State;
use crate::types::{ClipboardEntry, ControlInfo, Workspace};

fn age(unix: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(unix);
    let secs = now.saturating_sub(unix);
    if secs < 60 {
        format!("{secs}s ago")
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else {
        format!("{}h ago", secs / 3600)
    }
}

fn clipboard_row(item: &ClipboardEntry, k: &Kit) -> El {
    let content = item.content.clone();
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            col().grow(1.0).gap(2.0).children([
                text(&item.content)
                    .font(k.ty.small)
                    .color(k.c.text_base)
                    .truncate(),
                text(format!(
                    "{} · copied {}×{}",
                    age(item.created_at),
                    item.copied_count,
                    if item.is_url { " · url" } else { "" }
                ))
                .font(k.ty.caption())
                .color(k.c.text_faint),
            ]),
        )
        .child(
            Button::new("Copy")
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State| {
                    net::post_action(s, "/clipboard", json!({"content":content}));
                })
                .build(k),
        )
}

pub fn clipboard(s: &State, k: &Kit) -> El {
    let draft = TextInput::new(&s.clipboard_draft)
        .label("Copy text to desktop")
        .placeholder("Copy text to desktop…")
        .width(None)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.clipboard_draft)
        .on_submit(|s: &mut State, _| {
            let content = s.clipboard_draft.text.trim().to_string();
            if !content.is_empty() {
                net::post_action(s, "/clipboard", json!({"content":content}));
                s.clipboard_draft.text.clear();
            }
        })
        .build(k);
    let mut rows_vec = Vec::new();
    match &s.clipboard {
        None => rows_vec.push(empty_state("Loading clipboard…", k)),
        Some(items) if items.is_empty() => rows_vec.push(empty_state("Clipboard empty", k)),
        Some(items) => rows_vec.extend(items.iter().map(|item| clipboard_row(item, k))),
    }
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Clipboard", k))
            .child(el().grow(1.0))
            .children([
                Button::new("Refresh")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::refresh_once(s))
                    .build(k),
                Button::new("Clear")
                    .variant(ButtonVariant::GhostMuted)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::delete_action(s, "/clipboard"))
                    .build(k),
            ]),
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(draft.grow(1.0))
            .child(
                Button::new("Copy")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| {
                        let content = s.clipboard_draft.text.trim().to_string();
                        if !content.is_empty() {
                            net::post_action(s, "/clipboard", json!({"content":content}));
                            s.clipboard_draft.text.clear();
                        }
                    })
                    .build(k),
            ),
        card(k, col().w_full().gap(8.0).children(rows_vec)),
    ])
}

fn control_row(control: &ControlInfo, s: &State, k: &Kit) -> El {
    let id = control.id.clone();
    let kind = control.kind.clone();
    let current = control.value.unwrap_or(50);
    let action_button = if !control.supported {
        Button::new("Unavailable")
            .variant(ButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .disabled(true)
            .build(k)
    } else if control.kind == "toggle" {
        let next = !control.on.unwrap_or(false);
        Button::new(if next { "Turn on" } else { "Turn off" })
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| {
                net::post_action(
                    s,
                    "/controls",
                    json!({"id":id,"action":"toggle","value":null}),
                );
            })
            .build(k)
    } else if control.kind == "cycle" {
        Button::new("Next")
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| {
                net::post_action(
                    s,
                    "/controls",
                    json!({"id":id,"action":"next","value":null}),
                );
            })
            .build(k)
    } else {
        let level_id = control.id.clone();
        let level_value = s
            .control_levels
            .get(&control.id)
            .copied()
            .unwrap_or(current as f32);
        Slider::new(format!("control-{}", control.id), level_value)
            .range(0.0..=100.0)
            .step(5.0)
            .label(control.label.clone())
            .hide_label()
            .control_size(ControlSize::Small)
            .on_change(move |s: &mut State, value, done| {
                s.control_levels.insert(level_id.clone(), value);
                if done {
                    net::post_action(
                        s,
                        "/controls",
                        json!({"id":level_id,"action":"set","value":value.round() as i64}),
                    );
                }
            })
            .build(k)
            .w(170.0)
    };
    let state_text = match kind.as_str() {
        "toggle" => control
            .on
            .map(|on| if on { "on" } else { "off" })
            .unwrap_or("unsupported")
            .to_string(),
        "level" => control
            .value
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "unsupported".into()),
        _ => control
            .detail
            .clone()
            .unwrap_or_else(|| "unsupported".into()),
    };
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            col().grow(1.0).gap(2.0).children([
                text(&control.label)
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base),
                text(
                    control
                        .detail
                        .clone()
                        .unwrap_or_else(|| control.kind.clone()),
                )
                .font(k.ty.caption())
                .color(k.c.text_faint)
                .truncate(),
            ]),
        )
        .child(
            text(state_text)
                .font(k.ty.caption())
                .color(k.c.text_muted)
                .w(86.0)
                .align(Align::End),
        )
        .child(action_button)
}

pub fn controls(s: &State, k: &Kit) -> El {
    let mut rows_vec = Vec::new();
    match &s.controls {
        None => rows_vec.push(empty_state("Loading controls…", k)),
        Some(resp) if resp.controls.is_empty() => rows_vec.push(empty_state("No host controls", k)),
        Some(resp) => rows_vec.extend(
            resp.controls
                .iter()
                .map(|control| control_row(control, s, k)),
        ),
    }
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Controls", k))
            .child(el().grow(1.0))
            .child(
                Button::new("Refresh")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::refresh_once(s))
                    .build(k),
            ),
        card_children(
            k,
            vec![fact(
                "Platform",
                s.controls
                    .as_ref()
                    .map(|c| c.platform.clone())
                    .unwrap_or_else(|| "—".into()),
                k,
            )],
        ),
        card(k, col().w_full().gap(8.0).children(rows_vec)),
    ])
}

fn workspace_row(workspace: &Workspace, k: &Kit) -> El {
    let restore_id = workspace.id.clone();
    let delete_id = workspace.id.clone();
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            col().grow(1.0).gap(2.0).children([
                text(if workspace.name.is_empty() {
                    "Untitled workspace"
                } else {
                    &workspace.name
                })
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
                text(format!(
                    "{} windows · updated {}",
                    workspace.windows.len(),
                    age(workspace.updated_at)
                ))
                .font(k.ty.caption())
                .color(k.c.text_faint),
            ]),
        )
        .child(
            Button::new("Restore")
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State| {
                    net::post_action(s, format!("/workspaces/{restore_id}/restore"), json!({}));
                })
                .build(k),
        )
        .child(
            Button::new("Delete")
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State| {
                    net::delete_action(s, format!("/workspaces/{delete_id}"));
                })
                .build(k),
        )
}

pub fn workspaces(s: &State, k: &Kit) -> El {
    let name_input = TextInput::new(&s.workspace_name)
        .label("Workspace name")
        .placeholder("Workspace name")
        .width(None)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.workspace_name)
        .build(k);
    let mut rows_vec = Vec::new();
    match &s.workspaces {
        None => rows_vec.push(empty_state("Loading workspaces…", k)),
        Some(resp) if resp.workspaces.is_empty() => {
            rows_vec.push(empty_state("No saved workspaces", k))
        }
        Some(resp) => rows_vec.extend(
            resp.workspaces
                .iter()
                .map(|workspace| workspace_row(workspace, k)),
        ),
    }
    let permission = s
        .workspaces
        .as_ref()
        .map(|w| {
            if !w.supported {
                "unsupported on this host".into()
            } else {
                format!("permission: {}", w.permission)
            }
        })
        .unwrap_or_else(|| "—".into());
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Workspaces", k))
            .child(el().grow(1.0))
            .child(
                Button::new("Refresh")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::refresh_once(s))
                    .build(k),
            ),
        card_children(
            k,
            vec![
                fact("Status", permission, k),
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(name_input.grow(1.0))
                    .child(
                        Button::new("Capture current")
                            .control_size(ControlSize::Small)
                            .on_press(|s: &mut State| {
                                let name = s.workspace_name.text.trim().to_string();
                                net::post_action(s, "/workspaces", json!({"name":name}));
                                s.workspace_name.text.clear();
                            })
                            .build(k),
                    ),
            ],
        ),
        card(k, col().w_full().gap(8.0).children(rows_vec)),
    ])
}
