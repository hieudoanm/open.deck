use rune::{El, col, el, row, text};
use rune_kit::Kit;

pub fn fmt_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn fmt_rate(n: u64) -> String {
    format!("{}/s", fmt_bytes(n))
}

pub fn fmt_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let minutes = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn page_title(title: &str, k: &Kit) -> El {
    text(title).font(k.ty.body_medium).color(k.c.text_base)
}

pub fn muted_copy(copy: impl Into<String>, k: &Kit) -> El {
    text(copy.into()).font(k.ty.small).color(k.c.text_muted)
}

pub fn faint_copy(copy: impl Into<String>, k: &Kit) -> El {
    text(copy.into()).font(k.ty.caption()).color(k.c.text_faint)
}

pub fn mono_copy(copy: impl Into<String>, k: &Kit) -> El {
    text(copy.into()).font(k.ty.mono).color(k.c.text_base)
}

pub fn card(k: &Kit, child: El) -> El {
    col()
        .w_full()
        .px(14.0)
        .py(14.0)
        .gap(10.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .radius(10.0)
        .child(child)
}

pub fn card_children(k: &Kit, children: Vec<El>) -> El {
    card(k, col().w_full().gap(10.0).children(children))
}

pub fn fact(label: impl Into<String>, value: impl Into<String>, k: &Kit) -> El {
    row()
        .w_full()
        .items_center()
        .child(text(label.into()).font(k.ty.small).color(k.c.text_muted))
        .child(el().grow(1.0))
        .child(
            text(value.into())
                .font(k.ty.small_medium)
                .color(k.c.text_base)
                .align(rune::Align::End),
        )
}

pub fn metric_card(label: &str, value: String, detail: String, k: &Kit) -> El {
    card(
        k,
        col()
            .w_full()
            .gap(5.0)
            .child(text(label).font(k.ty.caption()).color(k.c.text_muted))
            .child(text(value).font(k.ty.body_medium).color(k.c.text_base))
            .child(
                text(detail)
                    .font(k.ty.caption())
                    .color(k.c.text_faint)
                    .truncate(),
            ),
    )
}

pub fn grid2(children: Vec<El>) -> El {
    row().w_full().gap(10.0).children(
        children
            .into_iter()
            .map(|child| child.grow(1.0).flex_basis(0.0)),
    )
}

pub fn scroll_page(children: Vec<El>) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .px(18.0)
                .py(18.0)
                .gap(14.0)
                .children(children),
        )
}

pub fn notice_bar(notice: &str, k: &Kit) -> El {
    if notice.trim().is_empty() {
        return el().h(0.0);
    }
    row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .radius(7.0)
        .fill(k.c.layer_02)
        .border(1.0, k.c.border_muted)
        .child(
            text(notice)
                .font(k.ty.caption())
                .color(k.c.text_muted)
                .truncate(),
        )
}

pub fn empty_state(copy: &str, k: &Kit) -> El {
    col()
        .w_full()
        .py(24.0)
        .center()
        .child(text(copy).font(k.ty.small).color(k.c.text_faint))
}
