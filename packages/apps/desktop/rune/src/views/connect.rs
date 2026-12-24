use rune::{Color, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Field, Kit, TextInput};

use crate::net;
use crate::state::State;
use crate::theme;

fn logo(k: &Kit) -> rune::El {
    col()
        .size(42.0, 42.0)
        .center()
        .radius(10.0)
        .fill(theme::accent(true))
        .child(text("OD").font(k.ty.ui_medium).color(Color::WHITE))
}

fn input_field(label: &'static str, control: rune::El, k: &Kit) -> rune::El {
    Field::new().label(label).control(control).build(k)
}

pub fn view(s: &State, k: &Kit) -> rune::El {
    let host = TextInput::new(&s.host)
        .label("Host")
        .placeholder("192.168.1.10")
        .width(None)
        .on_edit(|s: &mut State| &mut s.host)
        .on_submit(|s: &mut State, _| net::connect(s))
        .build(k);
    let port = TextInput::new(&s.port)
        .label("Port")
        .placeholder("47821")
        .width(None)
        .on_edit(|s: &mut State| &mut s.port)
        .on_submit(|s: &mut State, _| net::connect(s))
        .build(k);
    let token = TextInput::new(&s.token)
        .label("Pairing token")
        .placeholder("printed by open-deck-server")
        .width(None)
        .secure()
        .on_edit(|s: &mut State| &mut s.token)
        .on_submit(|s: &mut State, _| net::connect(s))
        .build(k);
    let pairing = TextInput::new(&s.pairing_link)
        .label("Pairing link")
        .placeholder("opendeck://connect?host=…&port=…&token=…")
        .width(None)
        .on_edit(|s: &mut State| &mut s.pairing_link)
        .on_change(|s: &mut State, _| net::apply_pairing_link(s))
        .on_submit(|s: &mut State, _| net::connect(s))
        .build(k);

    let mut form = col()
        .w(390.0)
        .px(24.0)
        .py(24.0)
        .gap(14.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .radius(14.0)
        .child(
            row().gap(12.0).items_center().child(logo(k)).child(
                col()
                    .gap(2.0)
                    .child(text("OpenDeck").font(k.ty.body_medium).color(k.c.text_base))
                    .child(
                        text("Your desktop, at a glance.")
                            .font(k.ty.small)
                            .color(k.c.text_muted),
                    ),
            ),
        )
        .child(row().gap(10.0).children([
            input_field("Host", host, k).grow(1.0).flex_basis(0.0),
            el().w(92.0).child(input_field("Port", port, k)),
        ]))
        .child(input_field("Pairing token", token, k))
        .child(input_field("Or paste a pairing link", pairing, k));

    if !s.link_message.is_empty() {
        form = form.child(
            text(&s.link_message)
                .font(k.ty.caption())
                .color(theme::success()),
        );
    }
    form = form.child(
        Button::new(if s.connecting {
            "Connecting…"
        } else {
            "Connect"
        })
        .variant(ButtonVariant::Submit)
        .disabled(s.connecting)
        .on_press(|s: &mut State, _: &mut rune::Tx| net::connect(s))
        .build(k)
        .w_full(),
    );
    if !s.connect_error.is_empty() {
        form = form.child(
            text(&s.connect_error)
                .font(k.ty.caption())
                .color(k.c.danger.fg)
                .center(),
        );
    }
    form = form.child(
        text("Same Wi-Fi as your computer · free & local")
            .font(k.ty.caption())
            .color(k.c.text_faint)
            .center(),
    );

    let theme_toggle = Button::new(s.theme.label())
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut State| s.theme = s.theme.cycle())
        .build(k);

    col()
        .w_full()
        .h_full()
        .fill(k.c.page)
        .child(
            rune::row()
                .w_full()
                .px(16.0)
                .pt(12.0)
                .child(rune::el().grow(1.0))
                .child(theme_toggle),
        )
        .child(rune::el().grow(1.0).center().child(form))
}
