//! A small desktop that looks as the settings say.

use rune::tok::{motion, space};
use rune::{Color, El, Transition, col, el, oklch, row};

use super::wallpapers::wallpaper;
use crate::hub::Hub;
use crate::metrics::{AppsInstalledRow, BarWidgetsRow, Metric, State};
use crate::theme::radius;
use crate::ui::kit::{Ui, app_icon, placeholder};

/// How large it is, of the real one.
const SCALE: f32 = 0.4;
const HIGH: f32 = 248.0;

/// The desktop these settings describe: bar, gaps, borders, corners, tiling and blur.
pub(super) fn desktop(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    // Until these are known it would show another desktop, and then change it.
    let shape = [Metric::WindowsLayout, Metric::WindowsGapsIn, Metric::WindowsGapsOut, Metric::BarPosition];
    if shape.iter().any(|metric| u.reading(*metric)) {
        return placeholder(p, el().key("screen").w_full().h(HIGH).radius(p.corner(radius::CARD)));
    }
    let position = s.metrics.text(Metric::BarPosition).unwrap_or("top");
    let upright = matches!(position, "left" | "right");
    let hue = |h: f32, l: f32| oklch(if p.dark { l } else { l + 0.38 }, 0.06, h);
    let screen = if upright { row() } else { col() };
    let screen = screen
        .key("screen")
        .role("image")
        .label(if s.active_hub == Hub::Bar {
            "Preview of the bar, the dock, and the windows"
        } else {
            "Preview of the bar, window spacing, borders, and tiling"
        })
        .w_full()
        .h(HIGH)
        .radius(p.corner(radius::CARD))
        .clip_rounded(p.corner(radius::CARD))
        .border(p.hair, p.t.card_border)
        .motion(motion::SNAPPY)
        .linear_gradient(125.0, [(0.0, hue(265.0, 0.34)), (0.55, hue(300.0, 0.38)), (1.0, hue(340.0, 0.44))]);
    // It fades in over the colors, which stay for one without a preview.
    let wallpaper = wallpaper(u).map(|image| {
        let layer = el().key("wallpaper").absolute(0.0, 0.0).w_full().h_full().a11y_hidden();
        // It covers the line around the screen.
        let layer = layer.radius(p.corner(radius::CARD)).border(p.hair, p.t.card_border);
        layer.pixels_fit(image.pixels(), rune::SurfaceFit::Fill).transition(Transition::opacity())
    });
    let screen = screen.children(wallpaper);
    let bar = (s.metrics.flag(Metric::BarVisible) != Some(false)).then(|| bar(u, upright));
    let thick = px(u, if upright { Metric::BarWidth } else { Metric::BarHeight });
    let dock = dock(u, SCALE, (position, if bar.is_some() { thick } else { 0.0 }));
    let screen = if matches!(position, "bottom" | "right") {
        screen.child(tiles(u)).children(bar)
    } else {
        screen.children(bar).child(tiles(u))
    };
    screen.children(dock)
}

/// What a setting is, also while its slider is moved.
fn number(u: &Ui, metric: Metric) -> f64 {
    u.s.moved(&metric.into()).or(u.s.metrics.number(metric)).unwrap_or(0.0)
}

fn px(u: &Ui, metric: Metric) -> f32 {
    number(u, metric).max(0.0) as f32 * SCALE
}

fn bar(u: &Ui, upright: bool) -> El {
    let (s, p) = (u.s, u.p);
    let bar = if upright {
        col().w(px(u, Metric::BarWidth)).h_full().py(space::S2).items_center()
    } else {
        row().w_full().h(px(u, Metric::BarHeight)).px(space::S2).center_y()
    };
    let looks = s.metrics.text(Metric::BarBackground);
    let clear = s.metrics.flag(Metric::WindowsBlur) == Some(false);
    let bar = bar.key("bar").gap(space::S1).children(on_bar(u, upright, looks == Some("none")));
    match looks {
        Some("none") => bar,
        // Omarchy lays 35% of its color over what is behind it, blurred and dimmed to 75%. In one layer that is this.
        Some("glassy") => {
            bar.fill(p.sidebar.mix(Color::BLACK, 0.32).alpha(0.51)).backdrop_blur(if clear { 0.0 } else { 4.0 })
        }
        _ => bar.fill(p.sidebar),
    }
}

/// The windows as they are laid out. Hyprland puts the inner gap on both sides of a window, so neighbours sit two
/// apart.
fn tiles(u: &Ui) -> El {
    let between = px(u, Metric::WindowsGapsIn) * 2.0;
    let window = |key: &'static str, focused: bool| window(u, key, focused);
    let stack = |key: &'static str, share: f32| col().key(key).grow(share).min_w(0.0).h_full().gap(between);
    let tiles = row().key("tiles").grow(1.0).min_h(0.0).min_w(0.0).padding(px(u, Metric::WindowsGapsOut)).gap(between);
    match u.s.metrics.text(Metric::WindowsLayout) {
        Some("scrolling") => tiles
            .child(stack("left", 1.0).child(window("w1", true)))
            .child(stack("middle", 1.0).child(window("w2", false)))
            .child(stack("right", 0.35).child(window("w3", false))),
        Some("floating") => tiles
            .padding(26.0)
            .gap(18.0)
            .child(stack("left", 1.0).pb(40.0).child(window("w1", true)))
            .child(stack("right", 0.8).pt(34.0).child(window("w2", false))),
        _ => {
            let split = row()
                .key("split")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .gap(between)
                .child(stack("split-a", 1.0).child(window("w3", false)))
                .child(stack("split-b", 1.0).child(window("w4", false)));
            tiles
                .child(stack("left", 1.0).child(window("w1", true)))
                .child(stack("right", 1.0).child(window("w2", false)).child(split))
        }
    }
}

fn window(u: &Ui, key: &'static str, focused: bool) -> El {
    let (s, p) = (u.s, u.p);
    let border = number(u, Metric::WindowsBorder) as f32;
    let round = s.rounding() * SCALE;
    // Hardly any looks the same as none in so small a drawing, so there is a bit more of it here.
    let solid = match s.metrics.text(Metric::WindowsTransparency) {
        Some("opaque") => 1.0,
        Some("glassy") => 0.7,
        _ => 0.9,
    };
    let line = |key: &'static str, w: f32, strong: bool| {
        el().key(key).h(4.0).w_frac(w).radius(2.0).fill(if strong { p.t.text_secondary } else { p.t.control_off })
    };
    let mut w = col()
        .key(key)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(space::S3)
        .gap(7.0)
        .radius(round)
        .clip_rounded(round)
        // Over any wallpaper what is in it has to stand out.
        .fill(p.t.bg.alpha(solid))
        .child(line("l1", 0.35, focused))
        .child(line("l2", 0.6, false))
        .child(line("l3", 0.5, false));
    if s.metrics.flag(Metric::WindowsBlur) == Some(true) {
        w = w.backdrop_blur(px(u, Metric::WindowsBlurSize) * 1.5);
    }
    if border > 0.0 {
        // Below about 1 pt the border stops reading as one, so the preview rounds up.
        w = w.border((border * SCALE).max(1.0), if focused { p.accent } else { p.text_tertiary.alpha(0.6) });
    }
    w
}

/// What is on the bar of that drawing. The page that has the widgets shows each of them in its place, without
/// saying which it is, and others only the workspaces.
fn on_bar(u: &Ui, upright: bool, clear: bool) -> Vec<El> {
    let (s, p) = (u.s, u.p);
    let mark = |key: String, long: f32, short: f32| {
        let (w, h) = if upright { (short, long) } else { (long, short) };
        let mark = el().key(key).size(w, h).radius(short / 2.0).fill(p.t.text_secondary);
        // Omarchy looks for a color that can be read on the wallpaper. This can be seen on any.
        if clear { mark.outline(1.0, 0.0, p.sidebar.alpha(0.4)) } else { mark }
    };
    let workspaces = || {
        (0..4).map(|i| {
            let dot = mark(format!("ws-{i}"), if i == 0 { 12.0 } else { 5.0 }, 5.0);
            if i == 0 { dot.fill(p.accent) } else { dot }
        })
    };
    let widgets = s.metrics.get(Metric::BarWidgets);
    if s.active_hub != Hub::Bar || !matches!(widgets.state, State::Ok | State::Stale) {
        return workspaces().collect();
    }
    let mut all = s.metrics.table::<BarWidgetsRow>();
    all.retain(|r| r.on);
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    let part = |key: &'static str, sections: &[&str]| {
        let there = sections.iter().flat_map(|section| all.iter().filter(move |r| r.section == *section));
        let marks = there.flat_map(|r| match r.id.rsplit('.').next().unwrap_or_default() {
            "workspaces" => workspaces().collect(),
            // These are words.
            "clock" | "active-window" => vec![mark(r.id.clone(), 30.0, 4.0)],
            "weather" | "elsewhen" => vec![mark(r.id.clone(), 14.0, 4.0)],
            _ => vec![mark(r.id.clone(), 5.0, 5.0)],
        });
        let part = if upright { col().w_full().items_center() } else { row().h_full().center_y() };
        part.key(key).gap(space::S1).children(marks.collect::<Vec<_>>())
    };
    // The others share what is left alike, so that the middle one is in the middle.
    let side = |part: El| if upright { part.h(0.0).grow(1.0) } else { part.w(0.0).grow(1.0) };
    vec![
        side(part("begin", &["left"])),
        part("middle", &["centerBegin", "center", "centerEnd"]),
        side(part("end", &["right"])).justify_end(),
    ]
}

/// The dock over the windows of that drawing, beside a bar that is at the same edge. It is only on the page that has
/// its settings, and faint while it hides, to show where it would come out.
fn dock(u: &Ui, scale: f32, (bar, thick): (&str, f32)) -> Option<El> {
    /// How many there are while that isn't known, with the button of all apps, and at most.
    const APPS: usize = 6;
    const MOST: usize = 12;
    let (s, p) = (u.s, u.p);
    let shown = s.metrics.text(Metric::DockVisibility).filter(|shown| *shown != "off")?;
    let position = s.metrics.text(Metric::DockPosition).filter(|_| s.active_hub == Hub::Bar)?;
    let upright = matches!(position, "left" | "right");
    // As large as Omarchy has them.
    let (icon, around) = (36.0 * scale, 6.0 * scale);
    let place = |i: usize| el().key(format!("app-{i}")).size(icon, icon);
    let plain = |i| place(i).radius(3.5).fill(p.t.text_secondary);
    let (pinned, apps) = (s.docked(), s.metrics.table::<AppsInstalledRow>());
    let known = !pinned.is_empty() || s.metrics.get(Metric::DockPinned).state == State::Ok;
    let count = if known { (pinned.len() + 1).min(MOST) } else { APPS };
    let app = |i: usize| {
        let of = i.checked_sub(1).and_then(|i| pinned.get(i));
        let file = of.and_then(|of| apps.iter().find(|app| app.id == *of)).map(|app| &*app.icon);
        file.and_then(|file| app_icon(u.s, file, place(i))).unwrap_or_else(|| plain(i))
    };
    let shelf = if upright { col() } else { row() };
    let mut shelf = shelf.key("shelf").gap(2.0 * around).padding(around).radius(4.0).children((0..count).map(app));
    // There are windows here, for which an automatic one is glassy.
    if s.metrics.text(Metric::DockBackground) != Some("none") {
        let clear = s.metrics.flag(Metric::WindowsBlur) == Some(false);
        shelf = shelf.fill(p.raised.alpha(0.8)).border(1.0, p.text_tertiary.alpha(0.6));
        shelf = shelf.backdrop_blur(if clear { 0.0 } else { 6.0 });
    }
    let shelf = shelf.opacity(if shown == "always" { 1.0 } else { 0.4 });
    let edge = 2.0 + if bar == position { thick } else { 0.0 };
    let layer = if upright { row().center_y() } else { col().items_center() };
    let layer = layer.key("dock").absolute(0.0, 0.0).w_full().h_full().a11y_hidden();
    Some(
        match position {
            "top" => layer.pt(edge),
            "left" => layer.pl(edge),
            "right" => layer.justify_end().pr(edge),
            _ => layer.justify_end().pb(edge),
        }
        .child(shelf),
    )
}
