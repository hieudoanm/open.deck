use rune::{El, col, el, row, text};
use rune_kit::{Button, ControlSize, Kit, TextInput};

use super::common::{card, card_children, empty_state, fact, mono_copy, page_title, scroll_page};
use crate::net;
use crate::state::State;

pub fn ip(s: &State, k: &Kit) -> El {
    let public_rows = if let Some(response) = &s.ip_info {
        if let Some(info) = &response.public {
            vec![
                fact("Public IP", &info.ip, k),
                fact(
                    "Version",
                    if info.version.is_empty() {
                        "—"
                    } else {
                        &info.version
                    },
                    k,
                ),
                fact(
                    "Location",
                    [
                        info.city.as_str(),
                        info.region.as_str(),
                        info.country_name.as_str(),
                    ]
                    .into_iter()
                    .filter(|v| !v.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
                    k,
                ),
                fact(
                    "Org",
                    if info.org.is_empty() {
                        "—"
                    } else {
                        &info.org
                    },
                    k,
                ),
                fact(
                    "ASN",
                    if info.asn.is_empty() {
                        "—"
                    } else {
                        &info.asn
                    },
                    k,
                ),
                fact(
                    "Timezone",
                    if info.timezone.is_empty() {
                        "—"
                    } else {
                        &info.timezone
                    },
                    k,
                ),
                fact("Provider", info.provider.as_deref().unwrap_or("—"), k),
            ]
        } else {
            vec![fact(
                "Public IP",
                s.ip_error.as_str().trim().if_empty("lookup failed"),
                k,
            )]
        }
    } else {
        vec![fact(
            "Public IP",
            if s.ip_error.is_empty() {
                "…"
            } else {
                s.ip_error.as_str()
            },
            k,
        )]
    };
    let mut interfaces = Vec::new();
    if let Some(response) = &s.ip_info {
        for interface in &response.interfaces {
            interfaces.push(
                row().w_full().items_center().gap(8.0).children([
                    text(&interface.name)
                        .font(k.ty.small_medium)
                        .color(k.c.text_base)
                        .w(110.0),
                    mono_copy(interface.addresses.join("  "), k)
                        .grow(1.0)
                        .truncate(),
                ]),
            );
        }
    }
    if interfaces.is_empty() {
        interfaces.push(empty_state("No LAN interfaces reported", k));
    }
    scroll_page(vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("IP", k))
            .child(el().grow(1.0))
            .child(
                Button::new("Reload")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| {
                        s.ip_info = None;
                        net::fetch_ip(s);
                    })
                    .build(k),
            ),
        card_children(
            k,
            [
                vec![text("Public").font(k.ty.ui_medium).color(k.c.text_base)],
                public_rows,
            ]
            .concat(),
        ),
        card_children(
            k,
            vec![
                text("Connection").font(k.ty.ui_medium).color(k.c.text_base),
                fact(
                    "Host",
                    format!("{}:{}", s.host_string(), s.port_string()),
                    k,
                ),
                fact("Socket", "ws:// plaintext", k),
                fact("QR host", &s.qr_host, k),
            ],
        ),
        card(
            k,
            col()
                .w_full()
                .gap(8.0)
                .child(
                    text("LAN interfaces")
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                )
                .children(interfaces),
        ),
    ])
}

fn dns_lines(result: &crate::types::DnsResult) -> Vec<String> {
    let mut lines = Vec::new();
    lines.extend(result.a.iter().map(|v| format!("A  {v}")));
    lines.extend(result.aaaa.iter().map(|v| format!("AAAA  {v}")));
    if !result.cname.is_empty() {
        lines.push(format!("CNAME  {}", result.cname));
    }
    lines.extend(result.mx.iter().map(|v| format!("MX  {v}")));
    lines.extend(result.ns.iter().map(|v| format!("NS  {v}")));
    lines.extend(result.txt.iter().map(|v| format!("TXT  {v}")));
    lines
}

pub fn dns(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.dns_domain)
        .label("Domain")
        .placeholder("example.com")
        .width(None)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.dns_domain)
        .on_submit(|s: &mut State, _| net::fetch_dns(s))
        .build(k);
    let mut rows_vec = Vec::new();
    if !s.dns_error.is_empty() {
        rows_vec.push(text(&s.dns_error).font(k.ty.small).color(k.c.danger.fg));
    } else if let Some(result) = &s.dns_result {
        let lines = dns_lines(result);
        if lines.is_empty() {
            rows_vec.push(empty_state("No records", k));
        } else {
            rows_vec.extend(lines.into_iter().map(|line| mono_copy(line, k)));
        }
    } else {
        rows_vec.push(empty_state("Resolve a domain on the host", k));
    }
    scroll_page(vec![
        page_title("DNS lookup", k),
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(input.grow(1.0))
            .child(
                Button::new("Resolve")
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| net::fetch_dns(s))
                    .build(k),
            ),
        card(k, col().w_full().gap(7.0).children(rows_vec)),
    ])
}

trait EmptyStr {
    fn if_empty<'a>(&'a self, fallback: &'a str) -> &'a str;
}

impl EmptyStr for str {
    fn if_empty<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.is_empty() { fallback } else { self }
    }
}
