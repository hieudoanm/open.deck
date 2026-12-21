use rune::{Color, El, Phase, PointerButton, SurfaceFit, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde_json::json;

use super::common::faint_copy;
use crate::state::State;

fn stream_dimensions(s: &State) -> (f32, f32, f32, f32) {
    let (fw, fh) = s.frame.size();
    let sw = s
        .hello
        .as_ref()
        .map(|h| h.stream_width)
        .unwrap_or(if fw > 0 { fw } else { 1280 }) as f32;
    let sh = s
        .hello
        .as_ref()
        .map(|h| h.stream_height)
        .unwrap_or(if fh > 0 { fh } else { 720 }) as f32;
    let dw = s
        .hello
        .as_ref()
        .map(|h| h.desktop_width)
        .unwrap_or(sw as u32) as f32;
    let dh = s
        .hello
        .as_ref()
        .map(|h| h.desktop_height)
        .unwrap_or(sh as u32) as f32;
    (sw.max(1.0), sh.max(1.0), dw.max(1.0), dh.max(1.0))
}

fn desktop_point(s: &State, x: f32, y: f32, w: f32, h: f32) -> Option<(i32, i32)> {
    let (sw, sh, dw, dh) = stream_dimensions(s);
    let scale = (w / sw).min(h / sh);
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let draw_w = sw * scale;
    let draw_h = sh * scale;
    let px = x - (w - draw_w) / 2.0;
    let py = y - (h - draw_h) / 2.0;
    if px < 0.0 || py < 0.0 || px > draw_w || py > draw_h {
        return None;
    }
    Some((
        (px / draw_w * dw).round() as i32,
        (py / draw_h * dh).round() as i32,
    ))
}

fn send_move(s: &State, x: f32, y: f32, w: f32, h: f32) {
    if let Some((x, y)) = desktop_point(s, x, y, w, h) {
        s.send_input_json(json!({"type":"mouse_move","x":x,"y":y}));
    }
}

fn button_name(button: PointerButton) -> &'static str {
    match button {
        PointerButton::Secondary => "right",
        PointerButton::Middle => "middle",
        PointerButton::Back => "back",
        PointerButton::Forward => "forward",
        _ => "left",
    }
}

fn key_button(label: &'static str, key: &'static str, k: &Kit) -> El {
    Button::new(label)
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut State| {
            s.send_input_json(json!({"type":"key","key":key,"state":"press"}));
        })
        .build(k)
}

pub fn view(s: &State, k: &Kit) -> El {
    let has_frame = s.frame.size().0 > 0;
    let mut stream = el()
        .key("remote-screen")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(Color::BLACK)
        .clip_rounded(10.0)
        .pixels_fit(&s.frame, SurfaceFit::Fit)
        .pointer_buttons([
            PointerButton::Secondary,
            PointerButton::Middle,
            PointerButton::Back,
            PointerButton::Forward,
        ])
        .on_pointer_move_local(|s: &mut State, ev, _| {
            send_move(s, ev.x, ev.y, ev.w, ev.h);
        })
        .on_drag(|s: &mut State, drag, tx| {
            send_move(s, drag.x, drag.y, drag.w, drag.h);
            if matches!(drag.phase, Phase::Down | Phase::Up) {
                let state = if drag.phase == Phase::Down {
                    "down"
                } else {
                    "up"
                };
                let button = button_name(tx.button());
                s.send_input_json(json!({"type":"mouse_button","button":button,"state":state}));
            }
        })
        .on_wheel(|s: &mut State, ev, _| {
            let dx = (ev.dx / 40.0).trunc().clamp(-10.0, 10.0) as i32;
            let dy = (ev.dy / 40.0).trunc().clamp(-10.0, 10.0) as i32;
            if dx != 0 || dy != 0 {
                s.send_input_json(json!({"type":"scroll","dx":dx,"dy":dy}));
            }
            true
        });
    if !has_frame {
        stream = stream.child(
            col().w_full().h_full().center().child(
                text(if s.connected {
                    "Waiting for frames…"
                } else {
                    "Connecting…"
                })
                .font(k.ty.small)
                .color(k.c.text_muted),
            ),
        );
    }

    let keys = row()
        .gap(4.0)
        .px(8.0)
        .py(5.0)
        .radius(18.0)
        .fill(Color::BLACK.alpha(0.68))
        .children([
            key_button("ESC", "Escape", k),
            key_button("TAB", "Tab", k),
            key_button("↵", "Return", k),
            key_button("⌫", "Backspace", k),
            key_button("◀", "ArrowLeft", k),
            key_button("▲", "ArrowUp", k),
            key_button("▼", "ArrowDown", k),
            key_button("▶", "ArrowRight", k),
        ])
        .absolute_frac(0.03, 0.93);

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(14.0)
        .py(14.0)
        .gap(8.0)
        .child(stream)
        .child(keys)
        .child(
            faint_copy(
                if s.can_control() {
                    format!(
                        "{} frames · {} compressed bytes · pointer, scroll, and keyboard forward to the host",
                        s.frame_seq, s.frame_bytes
                    )
                } else {
                    format!(
                        "{} frames · {} compressed bytes · view-only token",
                        s.frame_seq, s.frame_bytes
                    )
                },
                k,
            )
            .absolute_frac(0.03, 0.02),
    )
}
