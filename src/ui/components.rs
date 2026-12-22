//! Controls and rows shared by every hub.

use rune::tok::{TextStyle, motion, space};
use rune::{Color, Cx, Drag, El, Icon, Phase, Spring, col, el, icon, row, text};
use serde_json::json;

use crate::metrics::{History, Metric, State};
use crate::state::{AppState, Hub, Settings};
use crate::theme::{ACCENTS, Paint, SCHEMES, radius, scheme, type_};
use crate::ui::icons;

/// A handler that needs nothing but the state.
pub type Act = fn(&mut AppState);
/// A choice: the stored value and its label.
pub type Choice = (&'static str, &'static str);

const ROW_PAD: f32 = 12.0;

// Page structure

/// A hub's page: title, description, then its sections.
pub fn page(p: Paint, hub: Hub, sections: impl IntoIterator<Item = El>) -> El {
    col()
        .key(format!("hub-{}", hub.slug()))
        .w_full()
        .gap(space::S6)
        .child(page_header(p, hub.label(), hub.description()))
        .children(sections)
}

pub fn page_header(p: Paint, title: &str, subtitle: &str) -> El {
    col()
        .key("page-header")
        .gap(space::S1)
        .px(space::S1)
        .child(text(title).key("title").role("heading").level(1).font(type_::DISPLAY).color(p.t.text))
        .child(text(subtitle).key("subtitle").font(type_::BODY).color(p.t.text_secondary).wrap())
}

/// The surface everything on a page sits on.
pub fn card(p: Paint) -> El {
    col()
        .w_full()
        .fill(p.t.card)
        .radius(radius::CARD)
        .border(p.hair, p.t.card_border)
        .shadow(1.0, 2.0, p.t.shadow_soft)
}

/// A titled block with free-form content.
pub fn block(p: Paint, key: &str, title: &str, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .gap(space::S2)
        .child(
            text(title)
                .key("heading")
                .role("heading")
                .level(2)
                .font(type_::SECTION)
                .color(p.t.text_secondary)
                .ml(space::S1),
        )
        .child(content)
}

/// A titled card of rows with hairlines between them.
pub fn section(p: Paint, key: &str, title: &str, rows: Vec<El>) -> El {
    let mut body = card(p).key("card").padding(space::S1);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            body = body.child(divider(p).key(format!("sep-{i}")).mx(ROW_PAD));
        }
        body = body.child(r);
    }
    block(p, key, title, body)
}

fn divider(p: Paint) -> El {
    el().h(p.hair).fill(p.t.separator).a11y_hidden()
}

// Rows

/// A label, an optional hint under it, and a control at the trailing edge.
fn setting_row(p: Paint, key: &str, label: &str, hint: &str, control: El) -> El {
    let mut labels = col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(text(label).key("label").font(type_::STRONG).color(p.t.text));
    if !hint.is_empty() {
        labels = labels.child(text(hint).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap());
    }
    row()
        .key(key)
        .w_full()
        .min_h(if hint.is_empty() { 44.0 } else { 56.0 })
        .px(ROW_PAD)
        .py(space::S2)
        .gap(space::S6)
        .center_y()
        .radius(radius::CONTROL)
        .child(labels)
        .child(control)
}

/// A reading, not a control. Long values end in an ellipsis and show in full on hover.
pub fn value_row(p: Paint, key: &str, label: &str, value: impl Into<String>) -> El {
    let value = value.into();
    reading(p, key, label, value, type_::VALUE, p.t.text_secondary)
}

/// Something atmosd does not report yet, said plainly instead of filled in.
pub fn unreported_row(p: Paint, key: &str, label: &str) -> El {
    reading(p, key, label, "Not reported yet".into(), type_::HINT, p.text_tertiary)
}

/// What the machine says about `metric`, or why it can't. Not a control: Atmos can't change it yet.
pub fn metric_row(p: Paint, s: &AppState, key: &str, label: &str, metric: Metric) -> El {
    let (value, sure) = metric_text(s, metric, |v| metric.format(v));
    if sure { value_row(p, key, label, value) } else { reading(p, key, label, value, type_::HINT, p.text_tertiary) }
}

/// The text for a metric's only value, and whether it is a current reading rather than a remark.
pub fn metric_text(s: &AppState, metric: Metric, show: impl Fn(&crate::metrics::Value) -> String) -> (String, bool) {
    let now = s.metrics.get(metric);
    let reason = now.reason.as_deref().unwrap_or("no reason given");
    match (now.state, now.value()) {
        (State::Ok, Some(value)) => (show(value), true),
        (State::Pending, _) => ("Reading".into(), false),
        (State::Stale, Some(value)) => (format!("{} a while ago: {reason}", show(value)), false),
        _ => (format!("Not available: {reason}"), false),
    }
}

/// A line under a section's rows.
pub fn note_row(p: Paint, key: &str, note: &str) -> El {
    row()
        .key(key)
        .w_full()
        .px(ROW_PAD)
        .py(space::S2)
        .child(text(note).key("note").font(type_::HINT).color(p.t.text_secondary).wrap())
}

fn reading(p: Paint, key: &str, label: &str, value: String, font: TextStyle, color: Color) -> El {
    row()
        .key(key)
        .w_full()
        .h(40.0)
        .px(ROW_PAD)
        .gap(space::S6)
        .center_y()
        .justify_between()
        .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
        .child(
            text(value.clone())
                .key("value")
                .font(font)
                .color(color)
                .shrink()
                .truncate()
                .help_when_truncated(value),
        )
}

pub fn toggle_row(p: Paint, key: &str, label: &str, hint: &str, on: bool, flip: Act) -> El {
    setting_row(p, key, label, hint, toggle_switch(p, on).a11y_hidden())
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press(flip)
}

pub fn action_row(p: Paint, key: &str, label: &str, hint: &str, action: &str, on_press: Act) -> El {
    let control = button(p, &format!("{key}-button"), action, on_press);
    setting_row(p, key, label, hint, control)
}

/// A row that opens another hub.
pub fn link_row(p: Paint, hub: Hub) -> El {
    row()
        .key(format!("open-{}", hub.slug()))
        .w_full()
        .h(52.0)
        .px(ROW_PAD)
        .gap(space::S3)
        .center_y()
        .radius(radius::CONTROL)
        .role("button")
        .label(hub.label())
        .focusable(true)
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press(move |s: &mut AppState| s.active_hub = hub)
        .child(icon_badge(p, icons::hub(hub), false))
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(hub.label()).key("label").font(type_::STRONG).color(p.t.text))
                .child(
                    text(hub.description())
                        .key("hint")
                        .font(type_::HINT)
                        .color(p.t.text_secondary)
                        .truncate(),
                ),
        )
        .child(icon(&icons::CHEVRON, 16.0).key("chevron").color(p.text_tertiary).a11y_hidden())
}

pub fn choice_row(
    p: Paint,
    key: &str,
    label: &str,
    hint: &str,
    options: &'static [Choice],
    current: &str,
    choose: fn(&mut AppState, &'static str),
) -> El {
    setting_row(p, key, label, hint, segmented(p, key, label, options, current, choose))
}

// Controls

pub fn button(p: Paint, key: &str, label: &str, on_press: Act) -> El {
    row()
        .key(key)
        .h(28.0)
        .px(space::S3)
        .center()
        .radius(radius::CONTROL)
        .fill(p.raised)
        .border(p.hair, p.t.card_border)
        .shadow(1.0, 1.0, p.t.shadow_soft)
        .role("button")
        .label(label)
        .focusable(true)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.97)
        .on_press(on_press)
        .child(text(label).key("label").font(type_::LABEL).color(p.t.text).a11y_hidden())
}

pub fn toggle_switch(p: Paint, on: bool) -> El {
    let (w, h, knob) = (36.0, 21.0, 17.0);
    let inset = (h - knob) / 2.0;
    el().key("switch")
        .size(w, h)
        .radius(h / 2.0)
        .fill(if on { p.accent } else { p.t.control_off })
        .motion(motion::SNAPPY)
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute(if on { w - knob - inset } else { inset }, inset)
                .radius(knob / 2.0)
                .fill(p.t.knob)
                .shadow(1.0, 2.0, p.t.knob_shadow),
        )
}

/// A few exclusive choices, with a thumb that slides to the chosen one.
fn segmented(
    p: Paint,
    key: &str,
    label: &str,
    options: &'static [Choice],
    current: &str,
    choose: fn(&mut AppState, &'static str),
) -> El {
    let (h, pad) = (28.0, 2.0);
    let longest = options.iter().map(|(_, name)| name.chars().count()).max().unwrap_or(0);
    let seg = (longest as f32 * 7.0 + 22.0).max(52.0);
    let chosen = options.iter().position(|(value, _)| *value == current);

    let mut control = el()
        .key("segmented")
        .role("radiogroup")
        .label(label)
        .focus_group()
        .size(seg * options.len() as f32 + 2.0 * pad, h)
        .padding(pad)
        .radius(radius::CONTROL)
        .fill(p.t.control_track)
        .motion(motion::SNAPPY);
    if let Some(i) = chosen {
        control = control.child(
            el().key("thumb")
                .size(seg, h - 2.0 * pad)
                .absolute(pad + i as f32 * seg, pad)
                .radius(radius::CONTROL - pad)
                .fill(p.raised)
                .border(p.hair, p.t.card_border)
                .shadow(1.0, 2.0, p.t.shadow)
                .lead(motion::LEAD, motion::DEFAULT)
                .a11y_hidden(),
        );
    }
    let mut segments = row().key("segments");
    for (i, &(value, name)) in options.iter().enumerate() {
        let on = chosen == Some(i);
        segments = segments.child(
            el().key(format!("{key}-{value}"))
                .role("radio")
                .label(name)
                .checked(on)
                .focusable(true)
                .size(seg, h - 2.0 * pad)
                .center()
                .radius(radius::CONTROL - pad)
                .hover(if on { Color::TRANSPARENT } else { p.t.hover })
                .on_press(move |s: &mut AppState| choose(s, value))
                .child(
                    text(name)
                        .key("name")
                        .font(type_::LABEL)
                        .color(if on { p.t.text } else { p.t.text_secondary })
                        .a11y_hidden(),
                ),
        );
    }
    control.child(segments)
}

/// A numeric setting: where it lives, its range, and how it reads.
#[derive(Clone, Copy)]
pub struct Num {
    /// The backend's key.
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub get: fn(&Settings) -> f32,
    pub set: fn(&mut Settings, f32),
    pub show: fn(f32) -> String,
}

impl Num {
    fn snap(&self, v: f32) -> f32 {
        (self.min + ((v - self.min) / self.step).round() * self.step).clamp(self.min, self.max)
    }

    fn save(&self, s: &mut AppState) {
        let v = (self.get)(&s.settings);
        // Integer settings must stay integers: atmosd stores the value as sent.
        let value = if self.step.fract() == 0.0 {
            json!(v.round() as i64)
        } else {
            json!((f64::from(v) * 100.0).round() / 100.0)
        };
        s.persist(self.key, value);
    }

    fn step_by(&self, s: &mut AppState, steps: i32) {
        let old = (self.get)(&s.settings);
        let new = self.snap(old + steps as f32 * self.step);
        if new != old {
            (self.set)(&mut s.settings, new);
            self.save(s);
        }
    }
}

/// A slider with its value beside it. Dragging updates the window as it moves and saves once,
/// on release: each save starts an atmosd process.
pub fn slider_row(p: Paint, s: &AppState, num: &'static Num) -> El {
    let value = (num.get)(&s.settings).clamp(num.min, num.max);
    let control = row()
        .key("control")
        .gap(space::S3)
        .center_y()
        .child(slider(p, num, value))
        .child(
            row().key("value-box").w(58.0).justify_end().child(
                text((num.show)(value)).key("value").font(type_::VALUE).color(p.t.text_secondary).a11y_hidden(),
            ),
        );
    setting_row(p, num.key, num.label, num.hint, control)
}

fn slider(p: Paint, num: &'static Num, value: f32) -> El {
    let (w, h, knob, bar) = (176.0, 22.0, 16.0, 4.0);
    let travel = w - knob;
    let ratio = (value - num.min) / (num.max - num.min);
    let at = move |x: f32| num.snap(num.min + ((x - knob / 2.0) / travel).clamp(0.0, 1.0) * (num.max - num.min));
    let on_knob = move |x: f32, ratio: f32| (x - knob / 2.0 - ratio * travel).abs() <= knob / 2.0 + 2.0;

    el().key(format!("{}-slider", num.key))
        .role("slider")
        .label(num.label)
        .range_value(f64::from(value), f64::from(num.min), f64::from(num.max))
        .range_step(f64::from(num.step))
        .a11y_value((num.show)(value))
        .focusable(true)
        .size(w, h)
        .radius(h / 2.0)
        .motion(motion::SNAPPY)
        .on_step(move |s: &mut AppState, steps, _| num.step_by(s, steps))
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| match d.phase {
            Phase::Down => {
                d.data = (num.get)(&s.settings);
                if !on_knob(d.x, ratio) {
                    (num.set)(&mut s.settings, at(d.x));
                }
            }
            Phase::Move => {
                let start = (d.data - num.min) / (num.max - num.min);
                let grab = if on_knob(d.start_x, start) { d.start_x - knob / 2.0 - start * travel } else { 0.0 };
                (num.set)(&mut s.settings, at(d.x - grab));
                tx.instant();
            }
            Phase::Up if d.cancelled() => (num.set)(&mut s.settings, d.data),
            Phase::Up => {
                if (num.get)(&s.settings) != d.data {
                    num.save(s);
                }
            }
        })
        .child(
            el().key("track")
                .size(w, bar)
                .absolute(0.0, (h - bar) / 2.0)
                .radius(bar / 2.0)
                .fill(p.t.control_off)
                .a11y_hidden(),
        )
        .child(
            el().key("fill")
                .size(knob / 2.0 + ratio * travel, bar)
                .absolute(0.0, (h - bar) / 2.0)
                .radius(bar / 2.0)
                .fill(p.accent)
                .a11y_hidden(),
        )
        .child(
            el().key("knob")
                .size(knob, knob)
                .absolute(ratio * travel, (h - knob) / 2.0)
                .radius(knob / 2.0)
                .fill(p.t.knob)
                .border(p.hair, p.t.edge)
                .shadow(1.0, 3.0, p.t.knob_shadow)
                .a11y_hidden(),
        )
}

/// The seven accents, with a ring that glides to the chosen one.
pub fn accent_row(p: Paint, s: &AppState, choose: fn(&mut AppState, &'static str)) -> El {
    let (dot, gap, ring) = (18.0, 12.0, 26.0);
    let chosen = s.accent_index();
    let inset = (ring - dot) / 2.0;
    let mut dots = row()
        .key("swatches")
        .role("radiogroup")
        .label("Accent color")
        .focus_group()
        .gap(gap)
        .mr(inset)
        .motion(motion::SNAPPY)
        .child(
            el().key("ring")
                .size(ring, ring)
                .absolute(chosen as f32 * (dot + gap) - inset, -inset)
                .radius(ring / 2.0)
                .border(2.0, p.accent)
                .lead(Spring::new(0.22, 0.0), Spring::new(0.28, 0.0))
                .a11y_hidden(),
        );
    for (i, &(value, name)) in ACCENTS.iter().enumerate() {
        dots = dots.child(
            el().key(format!("accent-{value}"))
                .role("radio")
                .label(name)
                .help(name)
                .checked(i == chosen)
                .focusable(true)
                .size(dot, dot)
                .radius(dot / 2.0)
                .fill(Paint::swatch(scheme(&s.settings.theme), p.dark, i))
                .hover(p.t.hover)
                .press_scale(0.92)
                .on_press(move |s: &mut AppState| choose(s, value)),
        );
    }
    setting_row(p, "accent", "Accent", ACCENTS[chosen].1, dots)
}

/// Omarchy themes as small windows painted in their own colours.
pub fn theme_grid(p: Paint, s: &AppState, choose: fn(&mut AppState, &'static str)) -> El {
    let mut grid = el().key("themes").role("radiogroup").label("Theme").w_full().equal_columns(3).gap(space::S3);
    for scheme in &SCHEMES {
        let on = scheme.slug == s.settings.theme;
        let q = Paint::new(scheme, p.dark, s.accent_index(), false, 1.0 / p.hair);
        let slug = scheme.slug;
        let line = |key: &'static str, w: f32, c: Color| el().key(key).size(w, 4.0).radius(2.0).fill(c);
        let preview = row()
            .key("preview")
            .w_full()
            .h(72.0)
            .fill(q.t.bg)
            .radius(radius::CONTROL)
            .border(p.hair, p.t.card_border)
            .clip_rounded(radius::CONTROL)
            .child(
                col()
                    .key("side")
                    .w(34.0)
                    .h_full()
                    .fill(q.sidebar)
                    .px(7.0)
                    .pt(10.0)
                    .gap(6.0)
                    .child(line("s1", 20.0, q.accent))
                    .child(line("s2", 16.0, q.t.control_off))
                    .child(line("s3", 18.0, q.t.control_off)),
            )
            .child(
                col()
                    .key("main")
                    .grow(1.0)
                    .padding(10.0)
                    .gap(7.0)
                    .child(line("m1", 44.0, q.t.text))
                    .child(line("m2", 64.0, q.t.text_secondary))
                    .child(el().key("mcard").w_full().grow(1.0).radius(4.0).fill(q.t.card).border(p.hair, q.t.card_border)),
            );
        grid = grid.child(
            col()
                .key(format!("theme-{slug}"))
                .role("radio")
                .label(scheme.name)
                .checked(on)
                .focusable(true)
                .padding(6.0)
                .gap(space::S2)
                .radius(radius::CARD)
                .fill(if on { p.t.card } else { Color::TRANSPARENT })
                .border(if on { 2.0 } else { p.hair }, if on { p.accent } else { p.t.card_border })
                .hover(p.t.hover)
                .press_scale(0.98)
                .on_press(move |s: &mut AppState| choose(s, slug))
                .child(preview)
                .child(
                    text(scheme.name)
                        .key("name")
                        .font(type_::LABEL)
                        .color(if on { p.t.text } else { p.t.text_secondary })
                        .ml(space::S1)
                        .mb(2.0)
                        .a11y_hidden(),
                ),
        );
    }
    grid
}

/// An icon in a soft square, tinted when what it stands for is on.
pub fn icon_badge(p: Paint, glyph: &'static Icon, on: bool) -> El {
    row()
        .key("badge")
        .size(30.0, 30.0)
        .center()
        .radius(radius::CONTROL)
        .fill(if on { p.accent } else { p.t.control_track })
        .a11y_hidden()
        .child(icon(glyph, 17.0).key("glyph").color(if on { p.on_accent } else { p.t.text_secondary }))
}

/// A tile that shows whether something is on, for what Atmos can read but not change yet.
pub fn metric_tile(p: Paint, s: &AppState, key: &str, glyph: &'static Icon, label: &str, metric: Metric) -> El {
    let on = s.metrics.get(metric).flag() == Some(true);
    let (state, sure) = metric_text(s, metric, |v| metric.format(v));
    let spoken = format!("{label}: {state}");
    tile(p, key, glyph, label, on && sure, state).role("group").label(spoken)
}

/// A quick setting: the whole tile is the switch.
pub fn toggle_tile(p: Paint, key: &str, glyph: &'static Icon, label: &str, on: bool, flip: Act) -> El {
    tile(p, key, glyph, label, on, if on { "On" } else { "Off" }.into())
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .hover(p.t.hover)
        .press(p.t.press)
        .press_scale(0.98)
        .on_press(flip)
}

/// The labels are hidden from screen readers: the caller labels the tile as a whole.
fn tile(p: Paint, key: &str, glyph: &'static Icon, label: &str, on: bool, state: String) -> El {
    card(p).key(key).child(
        row()
            .key("tile")
            .h(54.0)
            .px(ROW_PAD)
            .gap(space::S3)
            .center_y()
            .child(icon_badge(p, glyph, on))
            .child(
                col()
                    .key("labels")
                    .a11y_hidden()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(label).key("label").font(type_::STRONG).color(p.t.text))
                    .child(
                        text(state.clone())
                            .key("state")
                            .font(type_::CAPTION)
                            .color(p.t.text_secondary)
                            .truncate()
                            .help_when_truncated(state),
                    ),
            ),
    )
}

// Readings

/// Lays tiles out in `n` equal columns.
pub fn grid(key: &str, n: usize, tiles: impl IntoIterator<Item = El>) -> El {
    el().key(key).w_full().equal_columns(n).gap(space::S3).children(tiles.into_iter().map(|t| t.min_w(0.0)))
}

/// One vital: what it is, how much, and `visual` under it. `caption` puts the number in context.
pub fn stat_tile(p: Paint, key: &str, label: &str, value: impl Into<String>, caption: &str, visual: Option<El>) -> El {
    let mut tile = card(p)
        .key(key)
        .padding(14.0)
        .gap(2.0)
        .child(text(label).key("label").font(type_::LABEL).color(p.t.text_secondary))
        .child(text(value.into()).key("value").font(type_::METRIC).color(p.t.text));
    if let Some(visual) = visual {
        tile = tile.child(el().key("visual").w_full().my(6.0).child(visual));
    }
    tile.child(text(caption).key("caption").font(type_::CAPTION).color(p.t.text_secondary).truncate())
}

pub fn meter(p: Paint, label: &str, ratio: f32) -> El {
    let ratio = ratio.clamp(0.0, 1.0);
    el().key("meter")
        .role("meter")
        .label(label)
        .range_value(f64::from(ratio), 0.0, 1.0)
        .w_full()
        .h(6.0)
        .radius(3.0)
        .fill(p.t.control_track)
        .clip_rounded(3.0)
        .motion(motion::CALM)
        .child(el().key("level").w_frac(ratio).h(6.0).radius(3.0).fill(p.level(ratio)))
}

pub fn meter_row(p: Paint, key: &str, label: &str, value: impl Into<String>, ratio: f32) -> El {
    row()
        .key(key)
        .w_full()
        .h(40.0)
        .px(ROW_PAD)
        .gap(space::S3)
        .center_y()
        .child(text(label).key("label").w(92.0).font(type_::STRONG).color(p.t.text))
        .child(el().key("bar").grow(1.0).child(meter(p, label, ratio)))
        .child(
            row()
                .key("value-box")
                .w(64.0)
                .justify_end()
                .child(text(value.into()).key("value").font(type_::VALUE).color(p.t.text_secondary)),
        )
}

/// Recent samples as a line over a faint fill. The scale follows the highest sample, with a
/// floor so an idle machine draws a low line rather than noise.
pub fn sparkline(p: Paint, label: &str, samples: &[f32], height: f32) -> El {
    let frame = el().key("sparkline").role("image").label(label).w_full().h(height);
    let (Some(&first), Some(&last)) = (samples.first(), samples.last()) else {
        return frame;
    };
    let top = samples.iter().copied().fold(0.2, f32::max) * 1.2;
    let y = |v: f32| (1.0 - v / top) * (height - 2.0) + 1.0;
    let (w, n) = (300.0, samples.len());
    let line: Vec<[f32; 2]> = if n == 1 {
        vec![[0.0, y(first)], [w, y(last)]]
    } else {
        samples.iter().enumerate().map(|(i, &v)| [i as f32 / (n - 1) as f32 * w, y(v)]).collect()
    };
    let mut area = line.clone();
    area.extend([[w, height], [0.0, height]]);
    frame.shape(
        rune::shape::Shape::new()
            .view_box(w, height)
            .fill(area, p.accent.alpha(0.12))
            .stroke(line, 1.5, p.accent),
    )
}

/// One bar per processor thread, from 0 to 100 percent, in thread order. `current` is false when
/// the values are old, which greys them.
pub fn thread_bars(p: Paint, threads: &[(u32, f64)], current: bool) -> El {
    const PER_ROW: usize = 64;
    let height = 48.0;
    let gap = if threads.len() > 24 { 3.0 } else { 5.0 };
    let rows = threads.chunks(PER_ROW).enumerate().map(|(i, chunk)| {
        let bars = chunk.iter().map(|&(thread, percent)| {
            let ratio = (percent as f32 / 100.0).clamp(0.0, 1.0);
            col()
                .key(format!("thread-{thread}"))
                .role("meter")
                .label(format!("Thread {thread}"))
                .range_value(percent, 0.0, 100.0)
                .grow(1.0)
                .h(height)
                .radius(3.0)
                .fill(p.t.control_track)
                .clip_rounded(3.0)
                .justify_end()
                .motion(motion::CALM)
                .child(
                    el().key("level")
                        .w_full()
                        .h(ratio * height)
                        .fill(if current { p.level(ratio) } else { p.t.control_off }),
                )
        });
        row().key(format!("row-{i}")).w_full().gap(gap).children(bars)
    });
    col().key("threads").w_full().gap(6.0).children(rows)
}

/// A share of the whole over time: the average as a line, the highest as a faint fill. The time
/// axis is what was asked for, so a time without readings stays empty.
pub fn history_chart(p: Paint, label: &str, history: &History, key: &str, height: f32) -> El {
    const W: f32 = 720.0;
    let points = history.points.get(key).map_or(&[][..], Vec::as_slice);
    let span = (history.to - history.from).max(1) as f64;
    let x = |at: f64| ((at - history.from as f64) / span).clamp(0.0, 1.0) as f32 * W;
    let y = |percent: f64| (1.0 - (percent as f32 / 100.0).clamp(0.0, 1.0)) * (height - 2.0) + 1.0;
    let step = history.step_ms as f64;
    let mut shape = rune::shape::Shape::new().view_box(W, height);
    for run in points.chunk_by(|a, b| b[0] - a[0] <= step * 1.5) {
        let (first, last) = (run[0], run[run.len() - 1]);
        // Each point stands for the step that begins there.
        let line = |of: fn(&[f64; 4]) -> f64| {
            let mut line: Vec<[f32; 2]> = run.iter().map(|q| [x(q[0]), y(of(q))]).collect();
            line.push([x(last[0] + step), y(of(&last))]);
            line
        };
        let mut area = line(|q| q[3]);
        area.extend([[x(last[0] + step), height], [x(first[0]), height]]);
        shape = shape.fill(area, p.accent.alpha(0.14)).stroke(line(|q| q[1]), 1.5, p.accent);
    }
    el().key("chart")
        .role("image")
        .label(label)
        .w_full()
        .h(height)
        .radius(3.0)
        .fill(p.t.control_track)
        .clip_rounded(3.0)
        .child(el().key("line").w_full().h(height).shape(shape))
}

/// The width of the page, for choosing column counts.
pub fn columns(cx: &Cx<AppState>, wide: usize, narrow: usize) -> usize {
    match cx.layout_with("page", |r| r[2] < 520.0) {
        Some(true) => narrow,
        _ => wide,
    }
}

/// `125.1 GB` from mebibytes.
pub fn gigabytes(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0)
}
