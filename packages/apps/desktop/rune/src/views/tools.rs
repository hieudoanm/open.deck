use std::time::{SystemTime, UNIX_EPOCH};

use jiff::ZonedDateTime;
use rune::{Align, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};
use serde_json::json;

use super::common::{
    card, card_children, empty_state, fact, faint_copy, grid2, mono_copy, muted_copy, page_title,
    scroll_page,
};
use crate::bookmarks::BOOKMARKS;
use crate::net;
use crate::state::State;
use crate::theme;
use crate::widgets_net;

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn section_label(label: &str, k: &Kit) -> El {
    text(label).font(k.ty.caption()).color(k.c.text_faint)
}

fn bookmark_row(label: &'static str, description: &'static str, href: &'static str, k: &Kit) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .px(9.0)
        .py(7.0)
        .radius(7.0)
        .fill(k.c.layer_02)
        .on_press(move |s: &mut State| {
            net::post_action(s, "/open", json!({"url":href}));
        })
        .child(
            col().grow(1.0).min_w(0.0).gap(1.0).children([
                text(label).font(k.ty.small_medium).color(k.c.text_base),
                text(description)
                    .font(k.ty.caption())
                    .color(k.c.text_faint)
                    .truncate(),
            ]),
        )
        .child(text("↗").font(k.ty.small).color(k.c.text_faint))
}

pub fn bookmarks(_s: &State, k: &Kit) -> El {
    let sections = [
        "Agents",
        "Code",
        "Google Workspace",
        "Messaging",
        "Microsoft Workspace",
        "Music",
        "Social",
        "Work",
    ];
    let mut children = vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Bookmarks", k))
            .child(el().grow(1.0))
            .child(muted_copy("Open on the host desktop", k)),
    ];
    for section in sections {
        let rows = BOOKMARKS
            .iter()
            .filter(|b| b.section == section)
            .map(|b| bookmark_row(b.label, b.description, b.href, k))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            continue;
        }
        children.push(card_children(
            k,
            [vec![section_label(section, k)], rows].concat(),
        ));
    }
    scroll_page(children)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }
    fn skip(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1
        }
    }
    fn eat(&mut self, byte: u8) -> bool {
        self.skip();
        if self.bytes.get(self.pos) == Some(&byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn ident(&mut self) -> String {
        self.skip();
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            self.pos += 1
        }
        String::from_utf8_lossy(&self.bytes[start..self.pos]).to_string()
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut value = self.term()?;
        loop {
            if self.eat(b'+') {
                value += self.term()?;
            } else if self.eat(b'-') {
                value -= self.term()?;
            } else {
                return Ok(value);
            }
        }
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut value = self.unary()?;
        loop {
            if self.eat(b'*') {
                value *= self.unary()?;
            } else if self.eat(b'/') {
                value /= self.unary()?;
            } else if self.eat(b'%') {
                value %= self.unary()?;
            } else {
                return Ok(value);
            }
        }
    }
    fn unary(&mut self) -> Result<f64, String> {
        if self.eat(b'+') {
            self.unary()
        } else if self.eat(b'-') {
            Ok(-self.unary()?)
        } else {
            self.power()
        }
    }
    fn power(&mut self) -> Result<f64, String> {
        let mut base = self.primary()?;
        while self.eat(b'!') {
            if base < 0.0 || base.fract() != 0.0 || base > 170.0 {
                return Err("factorial needs an integer from 0 to 170".into());
            }
            base = (1..=base as u64).fold(1.0, |acc, n| acc * n as f64);
        }
        if self.eat(b'^') {
            Ok(base.powf(self.unary()?))
        } else {
            Ok(base)
        }
    }
    fn primary(&mut self) -> Result<f64, String> {
        self.skip();
        if self.eat(b'(') {
            let value = self.expr()?;
            if !self.eat(b')') {
                return Err("missing closing parenthesis".into());
            }
            return Ok(value);
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            let name = self.ident().to_lowercase();
            if name == "pi" {
                return Ok(std::f64::consts::PI);
            }
            if name == "e" {
                return Ok(std::f64::consts::E);
            }
            let value = if self.bytes.get(self.pos) == Some(&b'(') {
                self.primary()?
            } else {
                self.unary()?
            };
            return match name.as_str() {
                "sqrt" => Ok(value.sqrt()),
                "abs" => Ok(value.abs()),
                "sin" => Ok(value.to_radians().sin()),
                "cos" => Ok(value.to_radians().cos()),
                "tan" => Ok(value.to_radians().tan()),
                "ln" => Ok(value.ln()),
                "log" => Ok(value.log10()),
                _ => Err(format!("unknown function {name}")),
            };
        }
        self.skip();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_digit() || self.bytes[self.pos] == b'.')
        {
            self.pos += 1
        }
        if start == self.pos {
            return Err("expected a number".into());
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .ok_or_else(|| "invalid number".into())
    }
}

fn eval_expression(input: &str) -> Result<f64, String> {
    let normalized = input
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace('π', "pi")
        .replace('√', "sqrt");
    let mut parser = Parser::new(&normalized);
    let value = parser.expr()?;
    parser.skip();
    if parser.pos != parser.bytes.len() {
        return Err("unexpected trailing input".into());
    }
    if value.is_finite() {
        Ok(value)
    } else {
        Err("result is not finite".into())
    }
}

fn format_number(value: f64) -> String {
    if value.abs() >= 1e12 || (value != 0.0 && value.abs() < 1e-8) {
        format!("{value:.6e}")
    } else {
        let out = format!("{value:.10}");
        out.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn calc_button(label: &'static str, k: &Kit) -> El {
    Button::new(label)
        .variant(if label == "=" {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Outline
        })
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut State| match label {
            "C" => s.calc_expr.text.clear(),
            "⌫" => {
                s.calc_expr.text.pop();
            }
            "=" => {
                let input = s.calc_expr.text.clone();
                if let Ok(value) = eval_expression(&input) {
                    s.calc_expr.text = format_number(value);
                }
            }
            _ => {
                let append = match label {
                    "sin" => "sin(",
                    "cos" => "cos(",
                    "tan" => "tan(",
                    "sqrt" => "sqrt(",
                    "ln" => "ln(",
                    "log" => "log(",
                    "x²" => "^2",
                    "10^" => "10^",
                    "n!" => "!",
                    "π" => "pi",
                    other => other,
                };
                s.calc_expr.text.push_str(append);
            }
        })
        .build(k)
        .w_full()
}

pub fn calculator(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.calc_expr)
        .label("Expression")
        .placeholder("2 + 2 * (3 - 1)")
        .width(None)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.calc_expr)
        .on_submit(|s: &mut State, _| {
            if let Ok(value) = eval_expression(&s.calc_expr.text) {
                s.calc_expr.text = format_number(value);
            }
        })
        .build(k);
    let result = eval_expression(&s.calc_expr.text)
        .map(format_number)
        .unwrap_or_else(|e| e);
    let rows = [
        ["C", "⌫", "(", ")"],
        ["7", "8", "9", "/"],
        ["4", "5", "6", "*"],
        ["1", "2", "3", "-"],
        ["0", ".", "^", "+"],
        ["sqrt", "sin", "cos", "="],
        ["ln", "log", "n!", "π"],
    ];
    let mut pad = Vec::new();
    for keys in rows {
        pad.push(
            row().w_full().gap(7.0).children(
                keys.into_iter()
                    .map(|label| calc_button(label, k).grow(1.0).flex_basis(0.0))
                    .collect::<Vec<_>>(),
            ),
        );
    }
    scroll_page(vec![
        page_title("Calculator", k),
        card_children(
            k,
            vec![
                input,
                row()
                    .w_full()
                    .items_center()
                    .child(text("Result").font(k.ty.small).color(k.c.text_muted))
                    .child(el().grow(1.0))
                    .child(mono_copy(result, k)),
            ],
        ),
        card(k, col().w_full().gap(7.0).children(pad)),
        card_children(
            k,
            vec![
                section_label("Supported", k),
                faint_copy(
                    "Operators + − × ÷ % ^, parentheses, pi, e, sqrt, abs, sin, cos, tan, ln and log.",
                    k,
                ),
            ],
        ),
    ])
}

type UnitDef = (&'static str, &'static str, f64);
type CategoryDef = (&'static str, &'static [UnitDef]);

const LINEAR: &[CategoryDef] = &[
    (
        "Length",
        &[
            ("Meter", "m", 1.0),
            ("Kilometer", "km", 1000.0),
            ("Centimeter", "cm", 0.01),
            ("Millimeter", "mm", 0.001),
            ("Mile", "mi", 1609.344),
            ("Yard", "yd", 0.9144),
            ("Foot", "ft", 0.3048),
            ("Inch", "in", 0.0254),
        ],
    ),
    (
        "Weight",
        &[
            ("Kilogram", "kg", 1.0),
            ("Gram", "g", 0.001),
            ("Milligram", "mg", 0.000001),
            ("Tonne", "t", 1000.0),
            ("Pound", "lb", 0.45359237),
            ("Ounce", "oz", 0.028349523125),
        ],
    ),
    (
        "Time",
        &[
            ("Second", "s", 1.0),
            ("Minute", "min", 60.0),
            ("Hour", "h", 3600.0),
            ("Day", "d", 86400.0),
            ("Week", "wk", 604800.0),
            ("Month", "mo", 2629746.0),
            ("Year", "yr", 31556952.0),
        ],
    ),
    (
        "Data",
        &[
            ("Byte", "B", 1.0),
            ("Kilobyte", "KB", 1024.0),
            ("Megabyte", "MB", 1048576.0),
            ("Gigabyte", "GB", 1073741824.0),
            ("Terabyte", "TB", 1099511627776.0),
            ("Bit", "bit", 0.125),
            ("Kilobit", "Kb", 128.0),
            ("Megabit", "Mb", 131072.0),
        ],
    ),
    (
        "Angle",
        &[
            ("Degree", "°", 1.0),
            ("Radian", "rad", 57.29577951308232),
            ("Gradian", "gon", 0.9),
            ("Arcminute", "′", 1.0 / 60.0),
            ("Arcsecond", "″", 1.0 / 3600.0),
        ],
    ),
];

fn category_name(index: usize) -> &'static str {
    match index {
        0..=4 => LINEAR[index].0,
        5 => "Temperature",
        6 => "Base",
        _ => "Roman",
    }
}

fn unit_count(index: usize) -> usize {
    match index {
        0..=4 => LINEAR[index].1.len(),
        5 => 3,
        6 => 4,
        _ => 2,
    }
}

fn unit_label(index: usize, unit: usize) -> String {
    match index {
        0..=4 => format!("{} ({})", LINEAR[index].1[unit].0, LINEAR[index].1[unit].1),
        5 => ["Celsius", "Fahrenheit", "Kelvin"][unit].into(),
        6 => ["Binary", "Octal", "Decimal", "Hexadecimal"][unit].into(),
        _ => ["Decimal", "Roman"][unit].into(),
    }
}

fn temperature(value: f64, from: usize, to: usize) -> f64 {
    let celsius = match from {
        0 => value,
        1 => (value - 32.0) * 5.0 / 9.0,
        _ => value - 273.15,
    };
    match to {
        0 => celsius,
        1 => celsius * 9.0 / 5.0 + 32.0,
        _ => celsius + 273.15,
    }
}

fn roman_encode(mut n: u64) -> String {
    const TABLE: [(u64, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, glyph) in TABLE {
        while n >= value {
            out.push_str(glyph);
            n -= value;
        }
    }
    out
}

fn roman_decode(input: &str) -> Option<u64> {
    fn value(c: char) -> Option<u64> {
        match c {
            'I' => Some(1),
            'V' => Some(5),
            'X' => Some(10),
            'L' => Some(50),
            'C' => Some(100),
            'D' => Some(500),
            'M' => Some(1000),
            _ => None,
        }
    }
    let chars = input.chars().collect::<Vec<_>>();
    if chars.is_empty() {
        return None;
    }
    let mut total: i64 = 0;
    for i in 0..chars.len() {
        let current = value(chars[i])?;
        let next = chars.get(i + 1).and_then(|c| value(*c)).unwrap_or(0);
        if current < next {
            total -= current as i64
        } else {
            total += current as i64
        }
    }
    u64::try_from(total).ok()
}

fn convert_value(input: &str, category: usize, from: usize, to: usize) -> Result<String, String> {
    if category <= 4 {
        let value = input
            .trim()
            .parse::<f64>()
            .map_err(|_| "enter a number".to_string())?;
        let rates = LINEAR[category].1;
        return Ok(format_number(value * rates[from].2 / rates[to].2));
    }
    if category == 5 {
        let value = input
            .trim()
            .parse::<f64>()
            .map_err(|_| "enter a number".to_string())?;
        return Ok(format_number(temperature(value, from, to)));
    }
    if category == 6 {
        let radix = [2u32, 8, 10, 16][from];
        let value = u64::from_str_radix(input.trim(), radix)
            .map_err(|_| "invalid integer for base".to_string())?;
        return Ok(match to {
            0 => format!("{value:b}"),
            1 => format!("{value:o}"),
            2 => value.to_string(),
            _ => format!("{value:X}"),
        });
    }
    if from == 0 {
        let value = input
            .trim()
            .parse::<u64>()
            .map_err(|_| "enter an integer".to_string())?;
        if value == 0 || value > 3999 {
            return Err("roman numerals support 1…3999".into());
        }
        Ok(roman_encode(value))
    } else {
        roman_decode(&input.trim().to_uppercase())
            .map(|v| v.to_string())
            .ok_or_else(|| "invalid roman numeral".to_string())
    }
}

fn choice_row(category: usize, unit: usize, selected: bool, target_from: bool, k: &Kit) -> El {
    Button::new(unit_label(category, unit))
        .variant(if selected {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Outline
        })
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut State| {
            if target_from {
                s.convert_from = unit
            } else {
                s.convert_to = unit
            }
        })
        .build(k)
}

fn unit_picker(s: &State, target_from: bool, k: &Kit) -> El {
    let count = unit_count(s.convert_category);
    let selected = if target_from {
        s.convert_from
    } else {
        s.convert_to
    };
    let rows = (0..count)
        .map(|unit| {
            choice_row(s.convert_category, unit, unit == selected, target_from, k)
                .grow(1.0)
                .flex_basis(0.0)
        })
        .collect::<Vec<_>>();
    col().w_full().gap(6.0).children(
        rows.chunks(3)
            .map(|chunk| row().w_full().gap(6.0).children(chunk.to_vec()))
            .collect::<Vec<_>>(),
    )
}

pub fn converter(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.convert_value)
        .label("Value")
        .placeholder("Enter a value")
        .width(None)
        .clear_button()
        .on_edit(|s: &mut State| &mut s.convert_value)
        .build(k);
    let category_buttons = (0..8)
        .map(|category| {
            Button::new(category_name(category))
                .variant(if category == s.convert_category {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Outline
                })
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State| {
                    s.convert_category = category;
                    s.convert_from = s.convert_from.min(unit_count(category) - 1);
                    s.convert_to = s.convert_to.min(unit_count(category) - 1);
                    if unit_count(category) > 1 && s.convert_from == s.convert_to {
                        s.convert_to = (s.convert_from + 1) % unit_count(category);
                    }
                })
                .build(k)
        })
        .collect::<Vec<_>>();
    let result = convert_value(
        &s.convert_value.text,
        s.convert_category,
        s.convert_from,
        s.convert_to,
    )
    .unwrap_or_else(|e| e);
    scroll_page(vec![
        page_title("Converter", k),
        card_children(
            k,
            vec![
                section_label("Category", k),
                col().w_full().gap(6.0).children(
                    category_buttons
                        .chunks(4)
                        .map(|chunk| row().w_full().gap(6.0).children(chunk.to_vec()))
                        .collect::<Vec<_>>(),
                ),
            ],
        ),
        grid2(vec![
            card_children(k, vec![section_label("From", k), unit_picker(s, true, k)]),
            card_children(k, vec![section_label("To", k), unit_picker(s, false, k)]),
        ]),
        card_children(
            k,
            vec![
                input,
                row()
                    .w_full()
                    .items_center()
                    .child(text("Result").font(k.ty.small).color(k.c.text_muted))
                    .child(el().grow(1.0))
                    .child(mono_copy(result, k)),
            ],
        ),
    ])
}

fn condition(code: i64) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        61 => "Light rain",
        63 => "Rain",
        65 => "Heavy rain",
        71 | 73 | 75 => "Snow",
        80..=82 => "Showers",
        95 => "Thunderstorm",
        96 | 99 => "Storm",
        _ => "Unknown",
    }
}

fn asset_rows(rows: &[widgets_net::AssetRow], k: &Kit) -> Vec<El> {
    rows.iter()
        .map(|asset| {
            let tint = if asset.change >= 0.0 {
                theme::success()
            } else {
                theme::danger()
            };
            row().w_full().items_center().gap(8.0).py(3.0).children([
                text(&asset.symbol)
                    .font(k.ty.small_medium)
                    .color(k.c.text_base)
                    .w(70.0),
                text(&asset.name)
                    .font(k.ty.caption())
                    .color(k.c.text_faint)
                    .grow(1.0)
                    .truncate(),
                text(format!("${:.2}", asset.price))
                    .font(k.ty.mono)
                    .color(k.c.text_base)
                    .align(Align::End)
                    .w(96.0),
                text(format!("{:+.2}%", asset.change))
                    .font(k.ty.caption())
                    .color(tint)
                    .align(Align::End)
                    .w(70.0),
            ])
        })
        .collect()
}

pub fn widgets(s: &State, k: &Kit) -> El {
    let refresh = Button::new("Refresh")
        .control_size(ControlSize::Small)
        .on_press(|s: &mut State| {
            s.weather = None;
            s.crypto = None;
            s.stocks = None;
            s.forex = None;
            s.widgets_error.clear();
            widgets_net::fetch_widgets(s);
        })
        .build(k);
    let weather_rows = s
        .weather
        .as_ref()
        .map(|rows| {
            rows.iter()
                .map(|w| {
                    row().w_full().items_center().gap(8.0).py(3.0).children([
                        text(w.city)
                            .font(k.ty.small_medium)
                            .color(k.c.text_base)
                            .w(110.0),
                        text(condition(w.code))
                            .font(k.ty.caption())
                            .color(k.c.text_faint)
                            .grow(1.0),
                        text(format!("{:.1}°C", w.temp_c))
                            .font(k.ty.mono)
                            .color(k.c.text_base)
                            .w(70.0)
                            .align(Align::End),
                        text(format!(
                            "feels {:.1}° · {}% · {:.0} km/h",
                            w.feels_c, w.humidity, w.wind_kmh
                        ))
                        .font(k.ty.caption())
                        .color(k.c.text_faint)
                        .w(190.0)
                        .align(Align::End),
                    ])
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|| vec![empty_state("Loading weather…", k)]);
    let crypto_rows = s
        .crypto
        .as_ref()
        .map(|rows| asset_rows(rows, k))
        .unwrap_or_else(|| vec![empty_state("Loading crypto…", k)]);
    let stock_rows = s
        .stocks
        .as_ref()
        .map(|rows| asset_rows(rows, k))
        .unwrap_or_else(|| vec![empty_state("Loading stocks…", k)]);
    let forex_rows = s
        .forex
        .as_ref()
        .map(|rows| {
            rows.iter()
                .map(|(code, rate)| fact(code, format!("{rate:.2} VND"), k))
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|| vec![empty_state("Loading forex…", k)]);
    let mut children = vec![
        row()
            .w_full()
            .items_center()
            .child(page_title("Widgets", k))
            .child(el().grow(1.0))
            .child(refresh),
    ];
    if !s.widgets_error.is_empty() {
        children.push(card_children(
            k,
            vec![
                text(format!("Some widgets failed: {}", s.widgets_error))
                    .font(k.ty.small)
                    .color(theme::warning()),
            ],
        ));
    }
    children.extend([
        grid2(vec![
            card_children(
                k,
                [vec![section_label("Weather", k)], weather_rows].concat(),
            ),
            card_children(
                k,
                [vec![section_label("VND exchange", k)], forex_rows].concat(),
            ),
        ]),
        grid2(vec![
            card_children(k, [vec![section_label("Crypto", k)], crypto_rows].concat()),
            card_children(k, [vec![section_label("Stocks", k)], stock_rows].concat()),
        ]),
    ]);
    scroll_page(children)
}

fn duration_text(seconds: f64) -> String {
    let negative = seconds < 0.0;
    let total = seconds.abs().round() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    let out = if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    };
    if negative { format!("-{out}") } else { out }
}

fn big_time(value: String, detail: String, k: &Kit) -> El {
    col().w_full().gap(6.0).center().children([
        text(value).font(k.ty.mono).color(k.c.text_base),
        text(detail).font(k.ty.caption()).color(k.c.text_faint),
    ])
}

fn timer_buttons(kind: &'static str, running: bool, k: &Kit) -> El {
    row().w_full().gap(7.0).center().children([
        Button::new(if running { "Pause" } else { "Start" })
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| {
                let now = unix_now();
                if kind == "countdown" {
                    if running {
                        if let Some(end) = s.countdown_end {
                            s.countdown_remaining = (end - now).max(0.0);
                            s.countdown_end = None;
                        }
                    } else {
                        let remaining = if s.countdown_remaining > 0.0 {
                            s.countdown_remaining
                        } else {
                            s.countdown_minutes
                                .text
                                .trim()
                                .parse::<f64>()
                                .unwrap_or(0.0)
                                .max(0.0)
                                * 60.0
                        };
                        if remaining > 0.0 {
                            s.countdown_end = Some(now + remaining);
                        }
                    }
                } else if running {
                    if let Some(end) = s.timer_end {
                        s.timer_remaining = (end - now).max(0.0);
                        s.timer_end = None;
                    }
                } else {
                    let remaining = if s.timer_remaining > 0.0 {
                        s.timer_remaining
                    } else {
                        s.timer_minutes
                            .text
                            .trim()
                            .parse::<f64>()
                            .unwrap_or(0.0)
                            .max(0.0)
                            * 60.0
                    };
                    if remaining > 0.0 {
                        s.timer_end = Some(now + remaining);
                    }
                }
            })
            .build(k),
        Button::new("Reset")
            .variant(ButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| {
                if kind == "countdown" {
                    s.countdown_end = None;
                    s.countdown_remaining = 0.0;
                } else {
                    s.timer_end = None;
                    s.timer_remaining = 0.0;
                }
            })
            .build(k),
    ])
}

pub fn clock(s: &State, k: &Kit) -> El {
    let now = unix_now();
    let local = ZonedDateTime::now();
    let date = format!(
        "{:04}-{:02}-{:02}",
        local.year(),
        local.month(),
        local.day()
    );
    let time = format!(
        "{:02}:{:02}:{:02}",
        local.hour(),
        local.minute(),
        local.second()
    );
    let countdown = if let Some(end) = s.countdown_end {
        end - now
    } else if s.countdown_remaining > 0.0 {
        s.countdown_remaining
    } else {
        s.countdown_minutes
            .text
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0)
            * 60.0
    };
    let timer = if let Some(end) = s.timer_end {
        end - now
    } else if s.timer_remaining > 0.0 {
        s.timer_remaining
    } else {
        s.timer_minutes.text.trim().parse::<f64>().unwrap_or(0.0) * 60.0
    };
    let stopwatch = s
        .stopwatch_start
        .map(|start| s.stopwatch_accum + now - start)
        .unwrap_or(s.stopwatch_accum);
    let pomodoro = s
        .pomodoro_end
        .map(|end| end - now)
        .unwrap_or(if s.pomodoro_break {
            5.0 * 60.0
        } else {
            25.0 * 60.0
        });
    let countdown_input = TextInput::new(&s.countdown_minutes)
        .label("Minutes")
        .width(None)
        .on_edit(|s: &mut State| &mut s.countdown_minutes)
        .build(k);
    let timer_input = TextInput::new(&s.timer_minutes)
        .label("Minutes")
        .width(None)
        .on_edit(|s: &mut State| &mut s.timer_minutes)
        .build(k);
    let mut cards = vec![
        card_children(
            k,
            vec![
                section_label("Date & time", k),
                big_time(time, format!("{date} · local time"), k),
            ],
        ),
        card_children(
            k,
            vec![
                section_label("Countdown", k),
                big_time(duration_text(countdown), "count down to zero".into(), k),
                countdown_input,
                timer_buttons("countdown", s.countdown_end.is_some(), k),
            ],
        ),
        card_children(
            k,
            vec![
                section_label("Timer", k),
                big_time(duration_text(timer), "simple repeatable timer".into(), k),
                timer_input,
                timer_buttons("timer", s.timer_end.is_some(), k),
            ],
        ),
        card_children(
            k,
            vec![
                section_label("Stopwatch", k),
                big_time(
                    duration_text(stopwatch),
                    if s.stopwatch_start.is_some() {
                        "running".into()
                    } else {
                        "paused".into()
                    },
                    k,
                ),
                row().w_full().gap(7.0).center().children([
                    Button::new(if s.stopwatch_start.is_some() {
                        "Pause"
                    } else {
                        "Start"
                    })
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| {
                        let now = unix_now();
                        if let Some(start) = s.stopwatch_start {
                            s.stopwatch_accum += now - start;
                            s.stopwatch_start = None;
                        } else {
                            s.stopwatch_start = Some(now);
                        }
                    })
                    .build(k),
                    Button::new("Reset")
                        .variant(ButtonVariant::GhostMuted)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State| {
                            s.stopwatch_start = None;
                            s.stopwatch_accum = 0.0;
                        })
                        .build(k),
                ]),
            ],
        ),
        card_children(
            k,
            vec![
                section_label("Pomodoro", k),
                big_time(
                    duration_text(pomodoro),
                    if s.pomodoro_break {
                        "break".into()
                    } else {
                        "focus".into()
                    },
                    k,
                ),
                row().w_full().gap(7.0).center().children([
                    Button::new(if s.pomodoro_end.is_some() {
                        "Pause"
                    } else {
                        "Start"
                    })
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut State| {
                        let now = unix_now();
                        if s.pomodoro_end.take().is_none() {
                            s.pomodoro_end =
                                Some(now + if s.pomodoro_break { 300.0 } else { 1500.0 });
                        }
                    })
                    .build(k),
                    Button::new("Reset")
                        .variant(ButtonVariant::GhostMuted)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State| {
                            s.pomodoro_end = None;
                            s.pomodoro_break = false;
                        })
                        .build(k),
                ]),
            ],
        ),
    ];
    if !s.clock_message.is_empty() {
        cards.push(card_children(
            k,
            vec![
                text(&s.clock_message)
                    .font(k.ty.small)
                    .color(theme::warning()),
            ],
        ));
    }
    scroll_page(vec![
        page_title("Clock", k),
        grid2(vec![cards.remove(0), cards.remove(0)]),
        grid2(vec![cards.remove(0), cards.remove(0)]),
        grid2(vec![
            cards.remove(0),
            if cards.is_empty() {
                el()
            } else {
                cards.remove(0)
            },
        ]),
    ])
}

pub fn world_clock(_s: &State, k: &Kit) -> El {
    const ZONES: [(&str, &str); 8] = [
        ("Dallas", "America/Chicago"),
        ("London", "Europe/London"),
        ("Ho Chi Minh", "Asia/Ho_Chi_Minh"),
        ("Seoul", "Asia/Seoul"),
        ("New York", "America/New_York"),
        ("Frankfurt", "Europe/Berlin"),
        ("Singapore", "Asia/Singapore"),
        ("Melbourne", "Australia/Melbourne"),
    ];
    let rows = ZONES
        .iter()
        .filter_map(|(city, zone)| {
            let zoned = ZonedDateTime::now().in_tz(zone).ok()?;
            let day = zoned.strftime("%a %Y-%m-%d").to_string();
            let time = format!(
                "{:02}:{:02}:{:02}",
                zoned.hour(),
                zoned.minute(),
                zoned.second()
            );
            Some(
                row().w_full().items_center().gap(8.0).py(6.0).children([
                    text(*city)
                        .font(k.ty.small_medium)
                        .color(k.c.text_base)
                        .w(120.0),
                    text(day)
                        .font(k.ty.caption())
                        .color(k.c.text_faint)
                        .grow(1.0),
                    text(time)
                        .font(k.ty.mono)
                        .color(k.c.text_base)
                        .align(Align::End),
                ]),
            )
        })
        .collect::<Vec<_>>();
    scroll_page(vec![
        page_title("World Clock", k),
        card(k, col().w_full().gap(3.0).children(rows)),
    ])
}

pub fn tick_clock(s: &mut State) {
    let now = unix_now();
    if let Some(end) = s.countdown_end
        && end <= now
    {
        s.countdown_end = None;
        s.countdown_remaining = 0.0;
        s.clock_message = "Countdown finished".into();
    }
    if let Some(end) = s.timer_end
        && end <= now
    {
        s.timer_end = None;
        s.timer_remaining = 0.0;
        s.clock_message = "Timer finished".into();
    }
    if let Some(end) = s.pomodoro_end
        && end <= now
    {
        s.pomodoro_break = !s.pomodoro_break;
        s.pomodoro_end = Some(now + if s.pomodoro_break { 300.0 } else { 1500.0 });
        s.clock_message = if s.pomodoro_break {
            "Focus complete — take a break"
        } else {
            "Break complete — back to focus"
        }
        .into();
    }
}

#[cfg(test)]
mod tests {
    use super::{convert_value, eval_expression, roman_decode, roman_encode};

    #[test]
    fn calculator_expressions() {
        assert_eq!(eval_expression("2+2*3").unwrap(), 8.0);
        assert_eq!(eval_expression("(2+2)*3").unwrap(), 12.0);
        assert_eq!(eval_expression("2^3!").unwrap(), 64.0);
        assert_eq!(
            eval_expression("sqrt(9)+pi").unwrap(),
            3.0 + std::f64::consts::PI
        );
        assert!((eval_expression("sin(90)").unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn converter_values() {
        assert_eq!(convert_value("1", 0, 1, 0).unwrap(), "1000");
        assert_eq!(convert_value("32", 5, 1, 0).unwrap(), "0");
        assert_eq!(convert_value("1010", 6, 0, 2).unwrap(), "10");
        assert_eq!(convert_value("2024", 7, 0, 1).unwrap(), "MMXXIV");
    }

    #[test]
    fn roman_round_trip() {
        for n in [1, 4, 9, 44, 999, 2024, 3999] {
            assert_eq!(roman_decode(&roman_encode(n)), Some(n));
        }
    }
}
