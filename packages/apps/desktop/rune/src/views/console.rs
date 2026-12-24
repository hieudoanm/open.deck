use rune::{El, col, el, row, text};
use rune_kit::shell::{Sidebar, SidebarRow, SidebarSection};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::common::notice_bar;
use super::{host_control, host_data, network, overview, pairing_server, screen, tools};
use crate::net;
use crate::state::{State, View};
use crate::theme;

fn nav_row(view: View, label: &'static str, current: View, k: &Kit) -> El {
    SidebarRow::new(label)
        .selected(current == view)
        .on_select(move |s: &mut State, _: &mut rune::Tx| {
            s.view = view;
            if view == View::Ip {
                net::fetch_ip(s);
            }
            if view == View::Widgets {
                crate::widgets_net::fetch_widgets(s);
            }
        })
        .build(k)
        .key(format!("nav-{label}"))
}

fn nav_section(
    title: &'static str,
    items: &[(View, &'static str)],
    current: View,
    k: &Kit,
) -> SidebarSection {
    SidebarSection::new(title).rows(
        items
            .iter()
            .map(|(view, label)| nav_row(*view, label, current, k)),
    )
}

fn sidebar(s: &State, k: &Kit) -> El {
    let session = [
        (View::Screen, "Screen"),
        (View::Overview, "Overview"),
        (View::Pairing, "Pairing"),
        (View::Server, "Server"),
    ];
    let host = [
        (View::System, "System"),
        (View::Ports, "Ports"),
        (View::Apps, "Apps"),
        (View::Clipboard, "Clipboard"),
        (View::Controls, "Controls"),
        (View::Workspaces, "Workspaces"),
    ];
    let network = [(View::Ip, "IP"), (View::Dns, "DNS")];
    let tools = [
        (View::Bookmarks, "Bookmarks"),
        (View::Calculator, "Calculator"),
        (View::Converter, "Converter"),
        (View::Widgets, "Widgets"),
        (View::Clock, "Clock"),
        (View::WorldClock, "World Clock"),
    ];
    let status = if s.connected {
        "Connected"
    } else {
        "Connecting"
    };
    Sidebar::new()
        .label("OpenDeck navigation")
        .inset(8.0)
        .row_gap(1.0)
        .header(
            row()
                .w_full()
                .items_center()
                .gap(9.0)
                .child(
                    col()
                        .size(28.0, 28.0)
                        .center()
                        .radius(7.0)
                        .fill(theme::accent(true))
                        .child(text("OD").font(k.ty.small_medium).color(rune::Color::WHITE)),
                )
                .child(
                    col().gap(1.0).children([
                        text("OpenDeck").font(k.ty.ui_medium).color(k.c.text_base),
                        text(format!("{}:{}", s.host_string(), s.port_string()))
                            .font(k.ty.caption())
                            .color(k.c.text_faint)
                            .truncate(),
                    ]),
                ),
        )
        .section(nav_section("Session", &session, s.view, k))
        .section(nav_section("Host", &host, s.view, k))
        .section(nav_section("Network", &network, s.view, k))
        .section(nav_section("Tools", &tools, s.view, k))
        .footer(
            col()
                .w_full()
                .gap(7.0)
                .child(
                    row().w_full().items_center().children([
                        el().size(7.0, 7.0).radius(4.0).fill(if s.connected {
                            theme::success()
                        } else {
                            theme::warning()
                        }),
                        text(status)
                            .font(k.ty.caption())
                            .color(k.c.text_muted)
                            .pl(6.0),
                        el().grow(1.0),
                    ]),
                )
                .child(
                    Button::new("Disconnect")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State| net::disconnect(s))
                        .build(k)
                        .w_full(),
                ),
        )
        .build(k)
}

fn content(s: &State, k: &Kit) -> El {
    match s.view {
        View::Screen => screen::view(s, k),
        View::Overview => overview::view(s, k),
        View::Pairing => pairing_server::pairing(s, k),
        View::Server => pairing_server::server(s, k),
        View::System => host_data::system(s, k),
        View::Ports => host_data::ports(s, k),
        View::Apps => host_data::apps(s, k),
        View::Clipboard => host_control::clipboard(s, k),
        View::Controls => host_control::controls(s, k),
        View::Workspaces => host_control::workspaces(s, k),
        View::Ip => network::ip(s, k),
        View::Dns => network::dns(s, k),
        View::Bookmarks => tools::bookmarks(s, k),
        View::Calculator => tools::calculator(s, k),
        View::Converter => tools::converter(s, k),
        View::Widgets => tools::widgets(s, k),
        View::Clock => tools::clock(s, k),
        View::WorldClock => tools::world_clock(s, k),
    }
}

pub fn view(s: &State, k: &Kit) -> El {
    let header = row()
        .w_full()
        .h(51.0)
        .px(16.0)
        .items_center()
        .gap(10.0)
        .fill(k.c.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(
            text(s.view.title())
                .font(k.ty.body_medium)
                .color(k.c.text_base),
        )
        .child(el().grow(1.0))
        .child(
            Button::new(s.theme.label())
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State| s.theme = s.theme.cycle())
                .build(k),
        )
        .child(
            text(if s.connected { "Live" } else { "Connecting" })
                .font(k.ty.caption())
                .color(if s.connected {
                    theme::success()
                } else {
                    theme::warning()
                }),
        )
        .child(
            Button::new("Refresh")
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State| net::refresh_once(s))
                .build(k),
        );

    row()
        .w_full()
        .h_full()
        .fill(k.c.page)
        .child(
            el().w(232.0)
                .h_full()
                .fill(k.c.bg_deep)
                .border_sides([0.0, 1.0, 0.0, 0.0], k.c.border_muted)
                .child(sidebar(s, k)),
        )
        .child(
            col()
                .grow(1.0)
                .h_full()
                .min_w(0.0)
                .child(header)
                .child(col().grow(1.0).min_h(0.0).child(content(s, k)))
                .child(el().px(16.0).py(4.0).child(notice_bar(&s.notice, k))),
        )
}
