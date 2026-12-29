use rune::{El, SurfaceFit, el, row, text};
use rune_kit::{Button, ControlSize, Kit};

use super::common::{card_children, fact, fmt_bytes, mono_copy, page_title, scroll_page};
use crate::net;
use crate::state::State;

pub fn pairing(s: &State, k: &Kit) -> El {
    let ws = format!(
        "ws://{}:{}/ws?token=••••••",
        s.host_string(),
        s.port_string()
    );
    let web = format!("http://{}:{}/", s.qr_host, s.port_string());
    scroll_page(vec![
        row().w_full().items_center().child(page_title("Pairing", k)),
        card_children(k, vec![
            text("Scan with the OpenDeck mobile app").font(k.ty.ui_medium).color(k.c.text_base),
            el().w_full().h(280.0).center().child(
                el().size(250.0, 250.0).radius(10.0).fill(rune::Color::WHITE).padding(10.0).pixels_fit(&s.qr, SurfaceFit::Fit),
            ),
            mono_copy(&s.qr_payload, k).truncate(),
            fact("LAN host", &s.qr_host, k),
            fact("Web console", web, k),
            fact("WebSocket", ws, k),
        ]),
        card_children(k, vec![
            text("Pairing contract").font(k.ty.ui_medium).color(k.c.text_base),
            text("The QR payload remains opendeck://connect?host=…&port=…&token=… so every OpenDeck companion scans the same code. Tokens stay local to this machine and are never relayed.")
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap(),
        ]),
    ])
}

pub fn server(s: &State, k: &Kit) -> El {
    let launch = format!(
        "cargo run --release -p open-deck-server -- --port {} --fps {}",
        s.port_string(),
        s.hello.as_ref().map(|h| h.fps).unwrap_or(15)
    );
    scroll_page(vec![
        row().w_full().items_center().child(page_title("Server", k)).child(el().grow(1.0)).child(
            Button::new("Refresh").control_size(ControlSize::Small).on_press(|s: &mut State| net::refresh_once(s)).build(k),
        ),
        card_children(k, vec![
            text("Running server").font(k.ty.ui_medium).color(k.c.text_base),
            fact("Address", format!("{}:{}", s.host_string(), s.port_string()), k),
            fact("Frames", s.frame_seq.to_string(), k),
            fact("Latest frame", fmt_bytes(s.frame_bytes as u64), k),
            fact("Desktop", s.hello.as_ref().map(|h| format!("{}×{}", h.desktop_width, h.desktop_height)).unwrap_or_else(|| "—".into()), k),
            fact("Stream", s.hello.as_ref().map(|h| format!("{}×{} @ {} fps", h.stream_width, h.stream_height, h.fps)).unwrap_or_else(|| "—".into()), k),
        ]),
        card_children(k, vec![
            text("Launch command").font(k.ty.ui_medium).color(k.c.text_base),
            text("This console connects to an already-running open-deck-server. Start one on the host with:").font(k.ty.small).color(k.c.text_muted).wrap(),
            mono_copy(launch, k).wrap(),
        ]),
    ])
}
