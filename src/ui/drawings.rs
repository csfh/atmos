//! The parts of a page that are more than a row.

use std::rc::Rc;

use rune::color::hex;
use rune::tok::{TextStyle, motion, space};
use rune::{Color, Cursor, El, Side, Spring, Transition, col, el, icon, oklch, row, text};

use crate::arrange::{self, Screen};
use crate::hub::Hub;
use crate::metrics::{
    Action, AppearanceIconSetsRow, AppearanceThemesRow, AppearanceWallpapersRow, AppsInstalledRow, BarWidgetsRow,
    BluetoothDevicesRow, Call, DisksMountedRow, DisplaysConnectedRow, Metric, State, Unit, Value, Work, storage, whole,
};
use crate::pages::{self, Drawing, Found, WALLPAPERS};
use crate::state::{AppState, Dialog, Span, Step, Target};
use crate::theme::{Paint, Palette, radius, type_};
use crate::ui::icons;
use crate::ui::kit::{
    self, CONTROL, LIVE, Moving, Pressed, Progress, ROW_PAD, Rest, Ringed, TILE_PAD, TIP_DELAY, Ui, app_icon, bare,
    by_keys, card, charge_meter, grid, heard, icon_button, meter, more_button, note_row, nothing, page_offers,
    placeholder, prose, rows, rows_between, safe, segmented, sentence, setting_row, skeleton, skeleton_line, sparkline,
    star, stat_tile, stepped, tile, tipped, told_whole, value_row,
};
use crate::ui::page::{link_row_by, remark, wellness_row};

const UNKNOWN: &str = "—";

pub fn draw(u: &Ui, drawing: Drawing) -> El {
    match drawing {
        Drawing::Vitals => vitals(u),
        // A row of the page.
        Drawing::Wellness => wellness_row(u),
        Drawing::Quick => quick(u),
        Drawing::Favorites => favorites(u),
        Drawing::Threads => threads(u),
        Drawing::Memory => memory(u),
        Drawing::Span => span(u),
        Drawing::Desktop => desktop(u),
        Drawing::Themes => themes(u),
        Drawing::Wallpapers => wallpapers(u),
        Drawing::IconSets => icon_sets(u),
        Drawing::Accents => accents(u),
        Drawing::Machine => machine(u),
        // It may not be there.
        Drawing::Arrangement => arrangement(u).unwrap_or_else(|| el().key("one-display")),
    }
}

/// A metric as text, or a dash while there is none.
fn shown(u: &Ui, metric: Metric) -> String {
    u.s.metrics.value(metric).map_or(UNKNOWN.into(), |v| pages::write(metric, v))
}

/// A metric as text, or None while it is being read.
fn read(u: &Ui, metric: Metric) -> Option<String> {
    (!u.reading(metric)).then(|| shown(u, metric))
}

/// A line for a drawing: `text`, unless the metric has something to say about itself. None while
/// it is being read.
fn caption(u: &Ui, metric: Metric, text: String) -> Option<String> {
    (!u.reading(metric)).then(|| remark(u.s.metrics.get(metric)).unwrap_or(text))
}

/// `said` in `font`, or a placeholder `w` wide in its place.
fn line(p: Paint, key: &str, said: Option<String>, font: TextStyle, color: Color, w: f32) -> El {
    match said {
        None => skeleton_line(p, key, font, w),
        Some(said) => text(said).key(key).font(font).color(color),
    }
}

// Overview

/// What the battery is doing and for how long, and that in fewer words.
fn battery_state(u: &Ui) -> (String, String) {
    let metrics = &u.s.metrics;
    let time = metrics.value(Metric::BatteryTimeLeft).filter(|_| metrics.get(Metric::BatteryTimeLeft).current());
    let time = time.map(|time| pages::write(Metric::BatteryTimeLeft, time));
    let short = match metrics.text(Metric::BatteryState) {
        Some("Discharging") => "On battery",
        // As with a limit on charging.
        Some("Waiting to charge" | "Waiting to discharge") => "Not charging",
        Some(state) if state != "Unknown" => state,
        _ => "Charge",
    };
    let long = match (short, time) {
        ("On battery", Some(time)) => format!("{time} left"),
        ("Charging", Some(time)) => format!("Full in {time}"),
        _ => short.into(),
    };
    (long, short.into())
}

/// The disk with the home folders, which mostly is that of the system.
fn home_disk(s: &AppState) -> Option<DisksMountedRow> {
    let all = s.metrics.table::<DisksMountedRow>().into_iter().filter(|disk| disk.size > 0.0);
    all.filter(|disk| matches!(&*disk.path, "/" | "/home")).max_by_key(|disk| disk.path.len())
}

fn vitals(u: &Ui) -> El {
    const HEIGHT: f32 = 34.0;
    let (s, p) = (u.s, u.p);
    let load = format!("Load {}", shown(u, Metric::SystemLoad));
    // A caption, or less of it where a tile has no room for all.
    let fitting = |full: String, short: String| {
        let needs = rune::text::advance(&full, type_::CAPTION).ceil();
        if (u.page - 2.0 * space::S3) / 3.0 - 2.0 * TILE_PAD >= needs { full } else { short }
    };
    // What it runs on, or at least by how much it is measured.
    let runs_on = shown(u, Metric::HardwareThreads);
    let threads = runs_on.rsplit(", ").next().unwrap_or_default();
    let load = fitting(format!("{load} · {runs_on}"), fitting(format!("{load} · {threads}"), load));
    let share = s.metrics.number(Metric::MemoryUsage).unwrap_or(0.0) / 100.0;
    // Its share is right above it.
    let total = format!("of {}", shown(u, Metric::MemoryTotal));
    let used = fitting(format!("{} {total}", shown(u, Metric::MemoryUsed)), total);
    // How full the battery is, or on a machine without one how much room there is or how long it has been on.
    let battery = s.metrics.number(Metric::BatteryCharge);
    // On Home each leads to more about it. Monitor has all of that below them.
    let to = |found: Found| (s.active_hub == Hub::Home).then_some(found);
    let chart = |metric: Metric| to(Found::on(Hub::Monitor, format!("chart {}", metric.name())));
    let third =
        |to, label: &str, value, caption, visual| stat_tile(u, ("vital-third", to), label, value, caption, visual);
    // Home has room for one of the two, and that of the disk says nothing once the machine should be restarted.
    let due = s.metrics.text(Metric::SystemRestartNeeded).is_some_and(|why| why != "No");
    let tells_disk = s.active_hub == Hub::Home && !due;
    let undecided = tells_disk && (u.reading(Metric::SystemRestartNeeded) || u.reading(Metric::DisksMounted));
    let third = if u.reading(Metric::BatteryCharge) || battery.is_none() && undecided {
        third(None, "", None, None, el().key("nothing").h(HEIGHT))
    } else if let Some(charge) = battery {
        let (long, short) = battery_state(u);
        third(
            to(Found::page(Hub::Power)),
            "Battery",
            read(u, Metric::BatteryCharge),
            caption(u, Metric::BatteryCharge, fitting(long, short)),
            el().key("mid").h(HEIGHT).w_full().center_y().child(charge_meter(u, charge)),
        )
    } else if let Some(disk) = home_disk(s).filter(|_| tells_disk) {
        let used = meter(p, "Disk space in use", disk.used / disk.size);
        third(
            to(Found::page(Hub::Disks)),
            "Disk space",
            Some(storage(disk.free)),
            Some(format!("Free of {}", whole(storage(disk.size)))),
            el().key("mid").h(HEIGHT).w_full().center_y().child(used),
        )
    } else {
        let restart = match s.metrics.text(Metric::SystemRestartNeeded) {
            Some("No") => "No restart needed",
            Some(_) => "Restart needed",
            None => "Since startup",
        };
        third(
            to(Found::page(Hub::System)),
            "Uptime",
            read(u, Metric::SystemUptime),
            caption(u, Metric::SystemUptime, restart.into()).filter(|_| !u.reading(Metric::SystemRestartNeeded)),
            el().key("nothing").h(HEIGHT),
        )
    };
    grid(
        "vitals",
        3,
        [
            stat_tile(
                u,
                ("vital-cpu", chart(Metric::CpuUsage)),
                "Processor",
                read(u, Metric::CpuUsage),
                caption(u, Metric::CpuUsage, load),
                sparkline(p, "Recent processor usage", &s.recent, HEIGHT),
            ),
            stat_tile(
                u,
                ("vital-memory", chart(Metric::MemoryUsage)),
                "Memory",
                read(u, Metric::MemoryUsage),
                caption(u, Metric::MemoryUsage, used),
                el().key("mid").h(HEIGHT).w_full().center_y().child(meter(p, "Memory in use", share)),
            ),
            third,
        ],
    )
}

/// What Wi-Fi or Bluetooth is connected to, which says more than that it is on.
fn connected(s: &AppState, metric: Metric) -> Option<String> {
    match metric {
        Metric::NetworkWifi => s.metrics.text(Metric::NetworkWifiName).filter(|name| !name.is_empty()).map(Into::into),
        Metric::BluetoothPowered => {
            let mut devices = s.metrics.table::<BluetoothDevicesRow>();
            devices.retain(|device| device.connected);
            match devices.as_slice() {
                [] => None,
                [one] => Some(one.name.clone()).filter(|name| !name.trim().is_empty()),
                more => Some(format!("{} devices", more.len())),
            }
        }
        _ => None,
    }
}

fn quick(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let glyphs = [
        (Metric::AppearanceDark, &icons::MOON, "Dark mode"),
        (Metric::DisplaysNightLight, &icons::SUN, "Night light"),
        (Metric::NotificationsDoNotDisturb, &icons::NOTIFICATIONS, "Do Not Disturb"),
        (Metric::NetworkWifi, &icons::NETWORK, "Wi-Fi"),
        (Metric::BluetoothPowered, &icons::BLUETOOTH, "Bluetooth"),
        (Metric::AudioMuted, &icons::SOUND, "Mute"),
    ];
    let tiles = glyphs.map(|(metric, glyph, label)| {
        let key = format!("quick {}", metric.name());
        let failed = match s.metrics.work(metric.name()) {
            Some(crate::metrics::Work::Failed(reason)) => Some(sentence(reason)),
            _ => None,
        };
        if u.reading(metric) {
            return tile(u, &key, glyph, label, false, None).role("group").label(format!("{label}: being read"));
        }
        let Some(on) = s.metrics.flag(metric) else {
            let state = remark(s.metrics.get(metric)).unwrap_or(UNKNOWN.into());
            return tile(u, &key, glyph, label, false, Some(&state)).role("group").label(format!("{label}: {state}"));
        };
        // The sound waves would say the opposite.
        let glyph = if metric == Metric::AudioMuted && on { &icons::MUTED } else { glyph };
        let more = failed.or_else(|| remark(s.metrics.get(metric))).or_else(|| connected(s, metric).filter(|_| on));
        let state = more.clone().unwrap_or(if on { "On" } else { "Off" }.into());
        // That it is on or off is told of any switch.
        let tile = tile(u, &key, glyph, label, on, Some(&state)).ringed(p, &key).press_scale(0.98);
        let tile = tile.description(more.as_deref().unwrap_or_default());
        let flip = move |s: &mut AppState| s.metrics.set(metric, Value::Flag(!on));
        u.needs_service(&key, crate::ui::kit::switchable(tile, p, label, on, flip))
    });
    grid("quick", u.columns(3, 2), tiles)
}

fn favorites(u: &Ui) -> El {
    let own_page = u.s.active_hub == Hub::Favorites;
    let all = u.s.favorites();
    let key_of = |hub: Hub| format!("favorite-{}", hub.slug());
    let keys = all.iter().map(|&hub| key_of(hub)).collect();
    let moving = Moving::of(u, keys, |s: &mut AppState, at, to| s.place_favorite(at, to));
    let link = |(at, hub): (usize, Hub)| {
        let key = key_of(hub);
        // Its icon is the handle: a finger on the rest scrolls the page.
        let handle = |icon: El| {
            let icon = icon.key(format!("handle-{}", hub.slug()));
            if !moving.can() {
                return icon;
            }
            moving.handle(u, at, icon).on_press(move |s: &mut AppState| {
                if !s.dropped {
                    s.lead(&Found::page(hub), &format!("open-{}", hub.slug()));
                }
            })
        };
        let offers = page_offers(u, hub);
        // A single one has nowhere to go, and its star is there already.
        let more = (own_page && all.len() > 1)
            .then(|| more_button(u, &key, &format!("{key} more"), hub.label(), offers.clone()));
        let link = kit::about(u, &key, offers, link_row_by(u, hub, handle)).min_w(0.0).grow(1.0);
        let row = row().key(key).w_full().center_y().child(link).on_key(by_keys(move |s, by, tx| {
            s.move_favorite(hub, by);
            tx.scroll_into_view(format!("favorite-{}", hub.slug()));
        }));
        let row = moving.place(u.p, at, row);
        if !own_page {
            return row;
        }
        row.pr(space::S2).gap(space::S1).children(more).child(star(
            u,
            hub,
            &format!("star-{}", hub.slug()),
            Some(hub.label()),
        ))
    };
    let mut links: Vec<_> = all.iter().copied().enumerate().map(link).collect();
    if links.is_empty() && own_page {
        let how = "Right-click a page in the sidebar, or press the star at its top, to add it here and on Home.";
        return nothing(u.p, "nothing-yet", &icons::FAVORITES, "No favorites yet", how);
    }
    if links.is_empty() {
        return rows(u.p, vec![note_row(u.p, "no-favorites", "Press the star at the top of a page to add it here.")]);
    }
    if own_page && all.len() > 1 {
        links.insert(0, note_row(u.p, "moving", "Drag a page by its icon to move it."));
    }
    let moved = u.s.moved_favorite.and_then(|hub| Some((hub, all.iter().position(|&of| of == hub)? + 1)));
    let said = moved.map(|(hub, at)| format!("{}, {at} of {}", hub.label(), all.len()));
    rows_between(u.p, links, &moving.lines).child(heard(said.unwrap_or_default()))
}

/// How high the bar of a thread is.
const THREAD: f32 = 48.0;

/// How busy each thread is.
fn threads(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let usage = s.metrics.get(Metric::CpuThreadUsage);
    let bars = usage.by_number();
    let frequency =
        s.metrics.number(Metric::CpuFrequency).map(|v| format!(" at {}", Unit::Hertz.format(v))).unwrap_or_default();
    let said = caption(
        u,
        Metric::CpuThreadUsage,
        format!("{} in use across {} threads{frequency}", shown(u, Metric::CpuUsage), bars.len()),
    );
    card(p)
        .key("threads-card")
        .padding(14.0)
        .gap(10.0)
        .child(if said.is_none() {
            placeholder(p, el().key("threads").w_full().h(THREAD).radius(p.corner(radius::CONTROL)))
        } else {
            thread_bars(u, &bars, usage.current())
        })
        .child(line(p, "caption", said, type_::HINT, p.t.text_secondary, 240.0).wrap())
}

/// One bar per processor thread, from 0 to 100 percent, in thread order. `current` is false when
/// the values are old, which greys them. There is no room to name them, so each tells its name and value
/// where the pointer is.
fn thread_bars(u: &Ui, threads: &[(u32, f64)], current: bool) -> El {
    const PER_ROW: usize = 64;
    let p = u.p;
    let height = THREAD;
    let gap = if threads.len() > 24 { 3.0 } else { 5.0 };
    let rows = threads.chunks(PER_ROW).enumerate().map(|(i, chunk)| {
        let bars = chunk.iter().map(|&(thread, percent)| {
            let ratio = (percent as f32 / 100.0).clamp(0.0, 1.0);
            let (key, name) = (format!("thread-{thread}"), format!("Thread {thread}"));
            let share = pages::write(Metric::CpuUsage, &Value::Number(percent));
            let told = if current { format!("{name}: {share}") } else { name.clone() };
            let bar = p
                .track(col())
                .key(key.clone())
                .role("meter")
                .label(name)
                .range_value(percent, 0.0, 100.0)
                .grow(1.0)
                .h(height)
                .radius(p.corner(3.0))
                .clip_rounded(p.corner(3.0))
                .justify_end()
                .motion(LIVE)
                .child(el().key("level").w_full().h(ratio * height).fill(if current {
                    p.level(ratio)
                } else {
                    p.t.control_off
                }));
            tipped(u, bar, &key, &told, (Side::Top, 0.0))
        });
        row().key(format!("row-{i}")).w_full().gap(gap).children(bars)
    });
    col().key("threads").w_full().min_h(height).gap(6.0).children(rows)
}

fn memory(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let share = (s.metrics.number(Metric::MemoryUsage).unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) as f32;
    let widest = rune::text::advance("88.8 GB", type_::VALUE).ceil();
    // What has a color is a part of the bar.
    let entry = |key: &'static str, color: Option<Color>, label: &str, value, widest: f32| {
        let dot = |color| el().key("dot").size(8.0, 8.0).radius(p.corner(2.0)).fill(color).a11y_hidden();
        // The rest of the bar is nearly as light as the card.
        let edge = |dot: El| if key == "free" { dot.border(p.hair, p.t.control_off) } else { dot };
        // As wide with every reading, so that nothing beside it moves.
        let value = line(p, "value", value, type_::VALUE, p.t.text, widest);
        row()
            .key(key)
            .gap(6.0)
            .center_y()
            .children(color.map(dot).map(edge))
            .child(text(label).key("label").font(type_::HINT).color(p.t.text_secondary))
            .child(if key == "swap" { value.truncate().min_w(widest).max_w(widest) } else { value.min_w(widest) })
    };
    // How much there is in all is told as text. Both of these are from the same reading.
    let free = match (s.metrics.number(Metric::MemoryUsed), s.metrics.number(Metric::MemoryUsage)) {
        (Some(used), Some(share)) if share > 0.0 => {
            let free = used * (100.0 - share).max(0.0) / share;
            Some(pages::write(Metric::MemoryUsed, &Value::Number(free)))
        }
        // Why there is none is the same for both.
        (None, _) => read(u, Metric::MemoryUsed),
        _ => read(u, Metric::MemoryUsage),
    };
    // No part of the bar shows how much of it that is.
    let total = s.metrics.text(Metric::MemorySwapTotal);
    let swap = match read(u, Metric::MemorySwapUsed) {
        Some(_) if u.reading(Metric::MemorySwapTotal) => None,
        used => used.map(|used| total.map_or(used.clone(), |total| format!("{used} of {total}"))),
    };
    // For any amount, or a narrow card would have a line less with a small one.
    let wider = rune::text::advance("888.8 GB of 888.8 GB", type_::VALUE).ceil();
    let bar = p.track(el()).key("bar").w_full().h(14.0).radius(p.corner(4.0)).clip_rounded(p.corner(4.0)).motion(LIVE);
    let legend = row()
        .key("legend")
        .gaps(space::S1, space::S6)
        .flex_wrap()
        .child(entry("used", Some(p.level(share)), "In use", read(u, Metric::MemoryUsed), widest))
        .child(entry("free", Some(p.t.control_track), "Free", free, widest))
        .child(entry("swap", None, "Swap in use", swap, wider));
    card(p)
        .key("memory-card")
        .padding(14.0)
        .gap(space::S3)
        .child(bar.child(el().key("used").w_frac(stepped(share)).h(14.0).fill(p.level(share))))
        .child(legend)
}

/// How far back the charts of a section go.
pub fn span(u: &Ui) -> El {
    const WIDTH: f32 = 179.0;
    let options = Span::ALL.map(|span| crate::metrics::Offered::new(span.label(), span.label()));
    let choose = |s: &mut AppState, label: &str| {
        s.look_back(Span::ALL.into_iter().find(|span| span.label() == label).unwrap_or_default());
    };
    segmented(u.p, "span", "Time range", &options, u.s.span.label(), WIDTH, choose)
}

// Look

/// How many themes show before "Show all": whole rows, whether there are three beside each other or two.
const THEMES: (usize, usize) = (9, 8);

/// Whether all themes show, or only the light or the dark ones. Among a few, or where all are alike, there is
/// nothing to choose.
pub fn shades(u: &Ui) -> Option<El> {
    const WIDTH: f32 = 163.0;
    const SHADES: [(&str, Option<bool>); 3] = [("All", None), ("Light", Some(false)), ("Dark", Some(true))];
    let s = u.s;
    let useful = if u.reading(Metric::AppearanceThemes) || u.reading(Metric::AppearanceTheme) {
        // As the last time, so that the heading keeps its height.
        s.prefs.lists.get(Metric::AppearanceThemes.name()).is_none_or(|room| room.rows > THEMES.0)
    } else {
        let all = s.metrics.table::<AppearanceThemesRow>();
        all.len() > THEMES.0 && all.iter().any(|t| t.dark) && all.iter().any(|t| !t.dark)
    };
    let now = SHADES.iter().find(|(_, dark)| *dark == s.dark_themes).map_or("", |(label, _)| label);
    let options = SHADES.map(|(label, _)| crate::metrics::Offered::new(label, label));
    let choose = |s: &mut AppState, label: &str| {
        s.dark_themes = SHADES.iter().find(|(own, _)| *own == label).and_then(|(_, dark)| *dark);
    };
    useful.then(|| segmented(u.p, "shades", "Themes to show", &options, now, WIDTH, choose))
}

/// The installed themes as small windows painted in their own colors, the active one first.
fn themes(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    let few = u.columns(THEMES.0, THEMES.1);
    let mut all = s.metrics.table::<AppearanceThemesRow>();
    let now = s.metrics.text(Metric::AppearanceTheme).unwrap_or_default().to_string();
    if u.reading(Metric::AppearanceThemes) || u.reading(Metric::AppearanceTheme) {
        let blank = |i: usize| {
            col()
                .key(format!("theme-{i}"))
                .padding(6.0)
                .gap(space::S2)
                .radius(p.corner(radius::CARD))
                .border(p.hair, p.t.card_border)
                .child(placeholder(p, el().key("preview").w_full().h(72.0).radius(p.corner(radius::CONTROL))))
                .child(skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0))
        };
        // As many as the last time. Omarchy comes with more than show at first.
        let count = s.prefs.lists.get(Metric::AppearanceThemes.name()).map_or(few + 1, |room| room.rows);
        let blanks = grid("themes", u.columns(3, 2), (0..few.min(count.max(1))).map(blank));
        let more = || row().key("more").w_full().justify_center().child(skeleton(p, "reading", 120.0, CONTROL));
        return col().key("themes-block").w_full().gap(space::S3).child(blanks).children((count > few).then(more));
    }
    if all.is_empty() || now.is_empty() {
        let said =
            remark(s.metrics.get(Metric::AppearanceThemes)).or_else(|| remark(s.metrics.get(Metric::AppearanceTheme)));
        return rows(p, vec![note_row(p, "no-themes", &said.unwrap_or("No themes".into()))]);
    }
    // One that was removed while it was in use still colors the desktop. Another can be picked.
    let chosen = all.iter().position(|t| t.slug == now);
    let first = s.first_theme.as_ref().and_then(|first| all.iter().position(|t| t.slug == *first));
    let lead = first.or(chosen).unwrap_or(0);
    let first = all.remove(lead);
    let lead = first.slug.clone();
    all.insert(0, first);
    // Not where the choice is gone, as when the last light theme was removed.
    let (kept, what) = match s.dark_themes.filter(|dark| all.iter().any(|t| t.dark == *dark)) {
        Some(true) => (Some(true), "dark themes"),
        Some(false) => (Some(false), "light themes"),
        None => (None, "themes"),
    };
    all.retain(|t| kept.is_none_or(|dark| t.dark == dark));
    let count = all.len();
    let shown = if s.shown.contains_key("themes") { count } else { few.min(count) };
    let next = all.get(shown).map(|theme| format!("theme-{}", theme.slug));
    all.truncate(shown);
    // How a change went is told on the card that was picked, if it shows.
    let attempt = s.metrics.attempt(Metric::AppearanceTheme);
    let told = attempt.is_some_and(|(tried, _)| all.iter().any(|t| *tried == Value::Text(t.slug.clone())));
    let keys: Vec<_> = all.iter().map(|t| pages::theme_place(&t.slug)).collect();
    let cards = all.into_iter().enumerate().map(|(i, theme)| {
        let work = attempt.filter(|(tried, _)| **tried == Value::Text(theme.slug.clone())).map(|(_, work)| work);
        returning(theme_card(u, theme, &now, &lead, work), &keys, i)
    });
    let mut out = col().key("themes-block").w_full().gap(space::S3);
    if !told && let Some(Work::Failed(reason)) = s.metrics.work(Metric::AppearanceTheme.name()) {
        out = out.child(prose(p, &sentence(reason)).key("outcome").font(type_::HINT).color(p.danger).wrap_anywhere());
    }
    if chosen.is_none() {
        let said = format!("The current theme, {now}, is no longer installed.");
        let hint = text(said).key("gone-theme").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
        out = out.child(row().key("gone").w_full().px(space::S1).child(hint.shrink().min_w(0.0)));
    }
    // Arrow keys press the radios they come to. Applying a theme on the way to another is too
    // much, so these are cells, which wait for Space.
    out = out.child(grid("themes", u.columns(3, 2), cards).role("grid").label("Theme").focus_group());
    // Without a next one all of them show.
    out.children((count > few).then(|| {
        let which = next.map_or(Rest::Fewer, Rest::More);
        kit::rest(p, "themes", count, what, which)
    }))
}

/// `lead` is the theme that comes first, and `work` how picking this one is going.
fn theme_card(u: &Ui, theme: AppearanceThemesRow, now: &str, lead: &str, work: Option<&Work>) -> El {
    let p = u.p;
    let q = Paint::new(Palette::of(&theme), false, 1.0 / p.hair).round_as(p);
    let line = |key: &'static str, w: f32, c: Color| el().key(key).size(w, 4.0).radius(2.0).fill(c);
    let side = col()
        .key("side")
        .w(34.0)
        .h_full()
        .fill(q.sidebar)
        .px(7.0)
        .pt(10.0)
        .gap(6.0)
        .child(line("s1", 20.0, q.accent))
        .child(line("s2", 16.0, q.t.control_off))
        .child(line("s3", 18.0, q.t.control_off));
    let main = col()
        .key("main")
        .grow(1.0)
        .padding(10.0)
        .gap(7.0)
        .child(line("m1", 44.0, q.t.text))
        .child(line("m2", 64.0, q.t.text_secondary))
        .child(
            el().key("mcard").w_full().grow(1.0).radius(p.corner(4.0)).fill(q.t.card).border(p.hair, q.t.card_border),
        );
    let preview =
        row().key("preview").w_full().h(72.0).radius(p.corner(radius::CONTROL)).border(p.hair, p.t.card_border);
    let preview = if theme.background.is_some() && theme.foreground.is_some() {
        preview.fill(q.t.bg).clip_rounded(p.corner(radius::CONTROL)).child(side).child(main)
    } else {
        // It doesn't say which colors it has, so none are made up.
        let nothing = icon(&icons::APPEARANCE, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden();
        preview.fill(p.t.control_track).center().child(nothing)
    };
    let (slug, lead) = (theme.slug.clone(), lead.to_string());
    let (key, on) = (pages::theme_place(&theme.slug), theme.slug == now);
    let removal = Call::new(Action::AppearanceRemoveTheme).with("slug", theme.slug.as_str());
    let work = removing(u, &removal, work);
    // The one in use stays.
    let remove = (theme.own && !on).then(|| ("The theme's folder is moved to the trash.".into(), removal));
    let card = choice_card(u, &key, (&theme.name, remove), on, preview, work, move |s| {
        if s.metrics.text(Metric::AppearanceTheme) != Some(&slug) {
            s.first_theme.get_or_insert(lead.clone());
            s.metrics.set(Metric::AppearanceTheme, Value::Text(slug.clone()));
        }
    });
    u.needs_service(&key, card)
}

/// Puts first what was in use and would be cut off behind the others. What is in sight stays where
/// it is when it is chosen.
fn in_sight(all: &mut Vec<AppearanceWallpapersRow>, used: &[&str]) {
    let at = |file: &str| all.iter().position(|w| w.file == file);
    let used: Vec<usize> = used.iter().filter_map(|file| at(file)).collect();
    // Each that goes first may push out another.
    let mut first = Vec::new();
    loop {
        let room = WALLPAPERS.saturating_sub(first.len());
        let cut: Vec<usize> = used.iter().copied().filter(|at| *at >= room).collect();
        if cut.len() == first.len() {
            break;
        }
        first = cut;
    }
    let mut rest: Vec<_> = std::mem::take(all).into_iter().map(Some).collect();
    let first: Vec<_> = first.into_iter().filter_map(|at| rest[at].take()).collect();
    all.extend(first.into_iter().chain(rest.into_iter().flatten()).take(WALLPAPERS));
}

/// The wallpapers of this theme in small.
fn wallpapers(u: &Ui) -> El {
    const TABLE: Metric = Metric::AppearanceWallpapers;
    const METRIC: Metric = Metric::AppearanceWallpaper;
    let (s, p) = (u.s, u.p);
    let columns = u.columns(3, 2);
    // As a screen is.
    let screen = || el().key("preview").w_full().aspect_ratio(16.0 / 9.0).radius(p.corner(radius::CONTROL));
    let more = |inner: El| row().key("more").w_full().justify_center().child(inner);
    // Its file may be gone. Another can be picked.
    let missing = (!u.reading(METRIC) && s.metrics.value(METRIC).is_none())
        .then(|| remark(s.metrics.get(METRIC)))
        .flatten()
        .map(|why| {
            let why = text(sentence(&why)).key("why").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
            row().key("missing").w_full().px(space::S1).child(why.shrink().min_w(0.0))
        });
    let block = move |cards: El, rest: Option<El>| {
        let hint =
            prose(p, "Includes wallpapers from the theme and your own, which are in `~/.config/omarchy/backgrounds`.")
                .key("hint");
        let hint = hint.font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().shrink().min_w(0.0);
        let hint = row().key("where").w_full().px(space::S1).child(hint);
        col().key("wallpapers-block").w_full().gap(space::S3).children(missing).child(cards).children(rest).child(hint)
    };
    if u.reading(TABLE) || u.reading(METRIC) {
        let blank = |i: usize| {
            let name = skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0);
            let card = col().key(format!("wallpaper-{i}")).padding(6.0).gap(space::S2).radius(p.corner(radius::CARD));
            card.border(p.hair, p.t.card_border).child(placeholder(p, screen())).child(name)
        };
        let count = s.prefs.lists.get(TABLE.name()).map_or(3, |room| room.rows).max(1);
        let blanks = grid("wallpapers", columns, (0..WALLPAPERS.min(count)).map(blank));
        let rest = (count > WALLPAPERS).then(|| more(skeleton(p, "reading", 120.0, CONTROL)));
        return block(blanks, rest);
    }
    let mut all = s.metrics.table::<AppearanceWallpapersRow>();
    let now = s.metrics.text(METRIC).unwrap_or_default();
    if all.is_empty() {
        let said = remark(s.metrics.get(TABLE)).or_else(|| remark(s.metrics.get(METRIC)));
        return rows(p, vec![note_row(p, "no-wallpapers", &said.unwrap_or("No wallpapers".into()))]);
    }
    let count = all.len();
    let card_key = |w: &AppearanceWallpapersRow| format!("wallpaper-{}", safe(&w.file));
    let every: Vec<_> = all.iter().map(card_key).collect();
    if !s.shown.contains_key("wallpapers") && count > WALLPAPERS {
        let mut used: Vec<_> = s.used_wallpapers.iter().map(String::as_str).collect();
        if !used.contains(&now) {
            used.insert(0, now);
            used.truncate(WALLPAPERS);
        }
        in_sight(&mut all, &used);
    }
    let attempt = s.metrics.attempt(METRIC);
    let keys: Vec<_> = all.iter().map(card_key).collect();
    let next = every.into_iter().find(|key| !keys.contains(key));
    let cards = all.into_iter().enumerate().map(|(i, w)| {
        let image = match w.preview.is_empty() {
            true => None,
            false => s.pictures.borrow_mut().of(w.preview.as_ref()),
        };
        let preview = match image {
            Some(image) if image.is_ready() => {
                screen().pixels_fit(image.pixels(), rune::SurfaceFit::Fill).border(p.hair, p.t.card_border)
            }
            // It is in a moment.
            Some(_) => screen().fill(p.t.control_track),
            None => screen()
                .fill(p.t.control_track)
                .center()
                .child(icon(&icons::APPEARANCE, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden()),
        };
        let work = attempt.filter(|(tried, _)| **tried == Value::Text(w.file.clone())).map(|(_, work)| work);
        let (key, on) = (&keys[i], w.file == now);
        let removal = Call::new(Action::AppearanceRemoveWallpaper).with("file", w.file.as_str());
        let work = removing(u, &removal, work);
        let next = if on { ", and another wallpaper is shown" } else { "" };
        let after = format!("The file is moved to the trash{next}.");
        let remove = w.own.then_some((after, removal));
        let card = choice_card(u, key, (&w.name, remove), on, preview, work, move |s| {
            if s.metrics.text(METRIC) != Some(&w.file) {
                s.metrics.set(METRIC, Value::Text(w.file.clone()));
            }
        });
        returning(u.needs_service(key, card), &keys, i)
    });
    let cards = grid("wallpapers", columns, cards).role("grid").label("Wallpaper").focus_group();
    let rest = (count > WALLPAPERS).then(|| {
        let which = next.map_or(Rest::Fewer, Rest::More);
        kit::rest(p, "wallpapers", count, "wallpapers", which)
    });
    block(cards, rest)
}

/// The sets of app icons, each with a few of its icons.
fn icon_sets(u: &Ui) -> El {
    const METRIC: Metric = Metric::AppearanceIcons;
    const TABLE: Metric = Metric::AppearanceIconSets;
    let (s, p) = (u.s, u.p);
    let columns = u.columns(3, 2);
    let ground = || {
        let ground = row().key("examples").w_full().h(64.0).center().gap(space::S2);
        ground.radius(p.corner(radius::CONTROL)).fill(p.t.control_track)
    };
    let block = |cards: El| {
        let about = "Original keeps the icons that apps come with. Your own sets are in `~/.config/omarchy/icons`.";
        let hint = prose(p, about).key("hint").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere();
        let hint = row().key("about-sets").w_full().px(space::S1).child(hint.shrink().min_w(0.0));
        col().key("icon-sets-block").w_full().gap(space::S3).child(cards).child(hint)
    };
    if u.reading(METRIC) {
        let blank = |i: usize| {
            let name = skeleton_line(p, "name", type_::LABEL, 64.0).ml(space::S1).mb(2.0);
            let card = col().key(format!("icon-set-{i}")).padding(6.0).gap(space::S2).radius(p.corner(radius::CARD));
            card.border(p.hair, p.t.card_border).child(placeholder(p, ground())).child(name)
        };
        let count = s.prefs.lists.get(TABLE.name()).map_or(3, |room| room.rows).max(1);
        return block(grid("icon-sets", columns, (0..count).map(blank)));
    }
    let now = s.metrics.text(METRIC).unwrap_or_default();
    let sets = &s.metrics.get(METRIC).options;
    if sets.is_empty() {
        let said = remark(s.metrics.get(METRIC)).unwrap_or("No icon sets".into());
        return rows(p, vec![note_row(p, "no-icon-sets", &said)]);
    }
    let looks = s.metrics.table::<AppearanceIconSetsRow>();
    let attempt = s.metrics.attempt(METRIC);
    let keys: Vec<_> = sets.iter().map(|set| format!("icon-set-{}", safe(&set.value))).collect();
    let cards = sets.iter().enumerate().map(|(i, set)| {
        let look = looks.iter().find(|look| look.name == set.value);
        let examples = look.map_or("", |look| &look.examples);
        let place = |i: usize| el().key(format!("example-{i}")).size(kit::ICON, kit::ICON).a11y_hidden();
        let icons: Vec<_> =
            examples.lines().enumerate().filter_map(|(i, file)| kit::app_icon(s, file, place(i))).collect();
        // They come a moment later, or can't be drawn.
        let plain = (icons.is_empty() && !u.reading(TABLE))
            .then(|| icon(&icons::APPLICATIONS, 20.0).key("nothing").color(p.t.text_secondary).a11y_hidden());
        let work = attempt.filter(|(tried, _)| **tried == Value::Text(set.value.clone())).map(|(_, work)| work);
        let (key, on, value) = (&keys[i], set.value == now, set.value.clone());
        let removal = Call::new(Action::AppearanceRemoveIconSet).with("name", set.value.as_str());
        let work = removing(u, &removal, work);
        // The one in use stays.
        let remove = (look.is_some_and(|look| look.own) && !on)
            .then(|| ("The icon set's folder is moved to the trash.".into(), removal));
        let picture = ground().children(icons).children(plain);
        let card = choice_card(u, key, (&set.label, remove), on, picture, work, move |s| {
            if s.metrics.text(METRIC) != Some(&value) {
                s.metrics.set(METRIC, Value::Text(value.clone()));
            }
        });
        returning(u.needs_service(key, card), &keys, i)
    });
    block(grid("icon-sets", columns, cards).role("grid").label("App icons").focus_group())
}

/// Whoever removes the card at `i` goes on from the one beside it.
fn returning(card: El, keys: &[String], i: usize) -> El {
    match keys.get(i + 1).or(keys[..i].last()) {
        Some(beside) => card.focus_return(beside.as_str()),
        None => card,
    }
}

/// How removing something goes, or else how choosing it does, and what to call that meanwhile.
fn removing<'a>(u: &Ui<'a>, removal: &Call, chosen: Option<&'a Work>) -> (Option<&'a Work>, &'static str) {
    match u.s.metrics.work(&removal.key()) {
        Some(going @ (Work::Busy | Work::Failed(_))) => (Some(going), "Removing…"),
        _ => (chosen, "Applying…"),
    }
}

/// Asks before it takes away a theme, a wallpaper, or an icon set that the user has added. `after` says what
/// happens to it, and `own` is the button that asks.
fn asks_to_remove(own: String, name: String, after: String, call: Call) -> impl Fn(&mut AppState) + Clone {
    move |s| {
        s.note_focus(Some(&own));
        s.ask(Dialog {
            title: match call.action {
                Action::AppearanceRemoveTheme => format!("Remove the theme {name}?"),
                Action::AppearanceRemoveIconSet => format!("Remove the icon set {name}?"),
                _ => format!("Remove the wallpaper {name}?"),
            },
            body: after.clone(),
            fields: Vec::new(),
            button: "Remove".into(),
            danger: true,
            target: Target::Run(call.clone()),
            step: Step::Asking,
        });
    }
}

/// Something to choose by its looks. `work` is how it is going, and what to call that meanwhile.
/// What was added can be removed: `removes` says what happens then, and does it. A right click offers the same.
fn choice_card(
    u: &Ui,
    key: &str,
    (name, removes): (&str, Option<(String, Call)>),
    on: bool,
    preview: El,
    (work, going): (Option<&Work>, &str),
    pick: impl Fn(&mut AppState) + 'static,
) -> El {
    let p = u.p;
    let pick = Rc::new(pick);
    let act = |does: &str, can: bool, run: kit::Pressing| kit::Act {
        does: does.into(),
        own: format!("{key} {}", does.to_lowercase()),
        can: can && !u.s.alone() && work != Some(&Work::Busy),
        danger: false,
        run,
    };
    let mut acts = vec![act("Apply", !on, {
        let pick = pick.clone();
        Rc::new(move |s, _| pick(s))
    })];
    let extra = removes.map(|(after, call)| {
        let own = format!("{key} remove");
        let ask = asks_to_remove(own.clone(), name.into(), after, call);
        let asks = ask.clone();
        acts.push(kit::Act { danger: true, ..act("Remove", true, Rc::new(move |s, _| asks(s))) });
        let button = icon_button(p, &own, &icons::CLOSE, &format!("Remove: {name}"), 24.0);
        // No card is higher for having one, and the cross stays near the corner.
        tipped(u, button.my(-5.0).mr(-2.0).pressed(ask), &own, "Remove", (Side::Top, TIP_DELAY))
    });
    // Over the picture, so that no card grows.
    let failed = match work {
        Some(Work::Failed(reason)) => Some(
            col()
                .key("failed")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(space::S2)
                .justify_center()
                .radius(p.corner(radius::CONTROL))
                .fill(p.t.card)
                .border(p.hair, p.t.card_border)
                .transition(Transition::opacity())
                .child(
                    told_whole(
                        u,
                        prose(p, &sentence(reason)).font(type_::HINT).color(p.danger).wrap_anywhere().max_lines(4),
                        &format!("{key} outcome"),
                        &bare(&sentence(reason)),
                        type_::HINT,
                    )
                    .live_region(rune::LiveRegion::Polite),
                ),
        ),
        _ => None,
    };
    // Omarchy takes a moment, for a theme more than one.
    let busy = (work == Some(&Work::Busy)).then(|| kit::working(p, going, type_::CAPTION));
    let card = col()
        .key(key)
        .role("gridcell")
        .label(name.to_string())
        .checked(on)
        .focusable(true)
        .focus_selected(on)
        .ringed_at(if on { kit::CLEAR } else { 0.0 }, p, key)
        .padding(6.0)
        .gap(space::S2)
        .radius(p.corner(radius::CARD))
        .fill(match on {
            // What a search led to.
            _ if u.s.sought.as_deref() == Some(key) => p.selected,
            true => p.t.card,
            false => Color::TRANSPARENT,
        })
        .border(if on { 2.0 } else { p.hair }, if on { p.accent } else { p.t.card_border })
        .hover(p.t.hover)
        .press_scale(0.98)
        .on_press(move |s: &mut AppState| pick(s))
        .child(
            col()
                .key("picture")
                .w_full()
                // Or its edge shows around the reason.
                .child(preview.opacity(if failed.is_some() { 0.0 } else { 1.0 }))
                .children(failed),
        )
        .child(
            row()
                .key("caption")
                .w_full()
                .px(space::S1)
                .pb(2.0)
                .gap(space::S2)
                .center_y()
                .child(told_whole(
                    u,
                    text(name)
                        .font(type_::LABEL)
                        .color(if on { p.t.text } else { p.t.text_secondary })
                        .group_color(p.t.text)
                        .grow(1.0)
                        .truncate()
                        .a11y_hidden(),
                    &format!("{key} name"),
                    name,
                    type_::LABEL,
                ))
                .children(busy)
                .children(extra),
        );
    kit::about(u, key, kit::entry_offers((name, ("", "")), acts), card)
}

/// GNOME's accents, which apps draw in these.
const ACCENTS: [(&str, &str); 9] = [
    ("blue", "#3584e4"),
    ("teal", "#2190a4"),
    ("green", "#3a944a"),
    ("yellow", "#c88800"),
    ("orange", "#ed5b00"),
    ("red", "#e62d42"),
    ("pink", "#d56199"),
    ("purple", "#9141ac"),
    ("slate", "#6f8396"),
];

/// The accents apps can have, with a ring that glides to the chosen one.
pub fn accents(u: &Ui) -> El {
    const METRIC: Metric = Metric::AppearanceAccent;
    let (s, p) = (u.s, u.p);
    let label = "Accent color";
    let hint = "Used by GTK apps, but not by Atmos.";
    if u.reading(METRIC) {
        return setting_row(p, METRIC.name(), label, hint, &Progress::default(), skeleton(p, "reading", 254.0, 18.0));
    }
    let Some(now) = s.metrics.text(METRIC) else {
        let said = remark(s.metrics.get(METRIC)).unwrap_or_default();
        return value_row(u, METRIC.name(), label, "", &said, false);
    };
    // With the ring as wide as the other controls, so that they begin where those do.
    let (dot, gap, ring) = (18.0, 11.0, 26.0);
    let inset = (ring - dot) / 2.0;
    // Each is pressed up to the next one, and all of them take no more room than their dots and the ring.
    let around = gap / 2.0;
    let mut dots = row().key("swatches").role("radiogroup").label(label).focus_group().motion(motion::SNAPPY);
    dots = dots.my(-around).ml(-around).mr(inset - around);
    if let Some(chosen) = ACCENTS.iter().position(|(name, _)| *name == now) {
        dots = dots.child(
            el().key("ring")
                .size(ring, ring)
                .absolute(chosen as f32 * (dot + gap) + around - inset, around - inset)
                .radius(ring / 2.0)
                .border(2.0, p.accent)
                .lead(Spring::new(0.22, 0.0), Spring::new(0.28, 0.0))
                .a11y_hidden(),
        );
    }
    for (name, color) in ACCENTS {
        let spoken = pages::option_label(METRIC, name);
        let key = format!("accent-{name}");
        let dot = el()
            .key(key.clone())
            .role("radio")
            .label(spoken.clone())
            .checked(name == now)
            .focusable(true)
            .focus_selected(name == now)
            .padding(around)
            .press_scale(0.92)
            .child(
                el().key("dot")
                    // Clear of the ring around the chosen one.
                    .ringed_at(inset, p, &key)
                    .size(dot, dot)
                    .radius(dot / 2.0)
                    .fill(hex(color).unwrap_or(p.accent))
                    .hover(p.t.hover)
                    .a11y_hidden(),
            )
            .on_press(move |s: &mut AppState| s.pick(METRIC, name));
        dots = dots.child(tipped(u, dot, &key, &spoken, (Side::Top, TIP_DELAY)));
    }
    let progress = Progress::of(u, [METRIC.name()]);
    let dots = u.needs_service(METRIC.name(), dots.description(progress.about(hint)));
    setting_row(p, METRIC.name(), label, hint, &progress, dots)
}

/// The wallpaper in use, in small, once there is something to see.
fn wallpaper(u: &Ui) -> Option<rune::Image> {
    let now = u.s.metrics.text(Metric::AppearanceWallpaper)?;
    let all = u.s.metrics.table::<AppearanceWallpapersRow>();
    let used = all.iter().find(|w| w.file == now && !w.preview.is_empty())?;
    u.s.pictures.borrow_mut().of(used.preview.as_ref()).filter(rune::Image::is_ready)
}

/// The desktop these settings describe, at about 40% scale: bar, gaps, borders, corners, tiling
/// and blur. Hyprland puts the inner gap on both sides of a window, so neighbours sit two apart.
fn desktop(u: &Ui) -> El {
    const SCALE: f32 = 0.4;
    const HIGH: f32 = 248.0;
    let (s, p) = (u.s, u.p);
    // Until these are known it would show another desktop, and then change it.
    let shape = [Metric::WindowsLayout, Metric::WindowsGapsIn, Metric::WindowsGapsOut, Metric::BarPosition];
    if shape.iter().any(|metric| u.reading(*metric)) {
        return placeholder(p, el().key("screen").w_full().h(HIGH).radius(p.corner(radius::CARD)));
    }
    let number = |metric: Metric| s.moved(&metric.into()).or(s.metrics.number(metric)).unwrap_or(0.0);
    let px = |metric| number(metric).max(0.0) as f32 * SCALE;
    let between = px(Metric::WindowsGapsIn) * 2.0;
    let border = number(Metric::WindowsBorder) as f32;
    let round = s.rounding() * SCALE;
    let blur = s.metrics.flag(Metric::WindowsBlur) == Some(true);
    // Hardly any looks the same as none in so small a drawing, so there is a bit more of it here.
    let solid = match s.metrics.text(Metric::WindowsTransparency) {
        Some("opaque") => 1.0,
        Some("glassy") => 0.7,
        _ => 0.9,
    };

    let window = |key: &'static str, focused: bool| {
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
        if blur {
            w = w.backdrop_blur(px(Metric::WindowsBlurSize) * 1.5);
        }
        if border > 0.0 {
            // Below about 1 pt the border stops reading as one, so the preview rounds up.
            w = w.border((border * SCALE).max(1.0), if focused { p.accent } else { p.text_tertiary.alpha(0.6) });
        }
        w
    };

    let stack = |key: &'static str, share: f32| col().key(key).grow(share).min_w(0.0).h_full().gap(between);
    let tiles = row().key("tiles").grow(1.0).min_h(0.0).min_w(0.0).padding(px(Metric::WindowsGapsOut)).gap(between);
    let tiles = match s.metrics.text(Metric::WindowsLayout) {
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
    };

    let position = s.metrics.text(Metric::BarPosition).unwrap_or("top");
    let upright = matches!(position, "left" | "right");
    let bar = if upright {
        col().w(px(Metric::BarWidth)).h_full().py(space::S2).items_center()
    } else {
        row().w_full().h(px(Metric::BarHeight)).px(space::S2).center_y()
    };
    let looks = s.metrics.text(Metric::BarBackground);
    let clear = s.metrics.flag(Metric::WindowsBlur) == Some(false);
    let bar = bar.key("bar").gap(space::S1).children(on_bar(u, upright, looks == Some("none")));
    let bar = match looks {
        Some("none") => bar,
        // Omarchy lays 35% of its color over what is behind it, blurred and dimmed to 75%. In one layer that is this.
        Some("glassy") => {
            bar.fill(p.sidebar.mix(Color::BLACK, 0.32).alpha(0.51)).backdrop_blur(if clear { 0.0 } else { 4.0 })
        }
        _ => bar.fill(p.sidebar),
    };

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
    let bar = (s.metrics.flag(Metric::BarVisible) != Some(false)).then_some(bar);
    let thick = px(if upright { Metric::BarWidth } else { Metric::BarHeight });
    let dock = dock(u, SCALE, (position, if bar.is_some() { thick } else { 0.0 }));
    let screen = if matches!(position, "bottom" | "right") {
        screen.child(tiles).children(bar)
    } else {
        screen.children(bar).child(tiles)
    };
    screen.children(dock)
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

/// Words in as many lines as they need to be no wider than `room`.
fn lines(words: &str, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split(' ') {
        match lines.last_mut() {
            Some(line) if rune::text::advance(&format!("{line} {word}"), type_::CAPTION) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// Where the displays are, to be dragged to where they stand. One alone has nothing to be beside.
pub fn arrangement(u: &Ui) -> Option<El> {
    const HEIGHT: f32 = 240.0;
    /// What stays free around them, wherever one goes.
    const EDGE: f32 = 8.0;
    /// How near an edge has to be to another to line up with it.
    const SNAP: f32 = 8.0;
    let (s, p) = (u.s, u.p);
    let rows = s.metrics.table::<DisplaysConnectedRow>();
    let now = arrange::screens(&rows);
    let framed = |ground: El, hint: El| {
        let hint = row().key("arrangement-hint").w_full().px(ROW_PAD).py(space::S2).child(hint.key("hint"));
        card(p).key("arrangement").clip_rounded(p.corner(radius::CARD)).child(ground).child(hint)
    };
    let ground = el().key("displays-ground").w_full().h(HEIGHT).fill(p.t.control_track);
    if rows.is_empty() && u.reading(Metric::DisplaysConnected) {
        // Its room, if there were several the last time.
        return pages::had_several_displays(s).then(|| framed(ground, skeleton_line(p, "hint", type_::HINT, 224.0)));
    }
    if now.len() < 2 {
        return None;
    }
    let work = s.arranged.as_ref().filter(|a| a.from == now).map(|a| (a, s.metrics.work(&a.key)));
    let busy = matches!(work, Some((_, Some(Work::Busy))));
    let (shown, failed) = match work {
        Some((_, Some(Work::Failed(reason)))) => (now.clone(), Some(sentence(reason))),
        Some((moved, _)) => (moved.to.clone(), None),
        None => (now.clone(), None),
    };

    let width = u.page;
    let [left, top, right, bottom] = arrange::around(&shown).map(|v| v as f32);
    let [across, down] = arrange::reach(&shown).map(|v| v as f32);
    let scale = ((width / 2.0 - EDGE) / across).min((HEIGHT / 2.0 - EDGE) / down);
    let origin = [(width - (left + right) * scale) / 2.0, (HEIGHT - (top + bottom) * scale) / 2.0];
    let points = move |by: [f32; 2]| by.map(|v| (v / scale).round() as i32);
    let snap = (SNAP / scale) as i32;

    let held = s.held.as_ref().filter(|(name, _)| !busy && shown.iter().any(|s| s.name == *name));
    // While one is held the others show how they will be, seen from the first of them.
    let landing = held.map(|(name, by)| {
        let next = arrange::moved(&shown, name, points(*by), snap);
        let first = shown.iter().zip(&next).find(|(s, _)| s.name != *name);
        let over = first.map_or([0, 0], |(was, is)| [was.x - is.x, was.y - is.y]);
        next.into_iter().map(|n| Screen { x: n.x + over[0], y: n.y + over[1], ..n }).collect::<Vec<_>>()
    });
    let place = |s: &Screen| {
        let at = [origin[0] + s.x as f32 * scale, origin[1] + s.y as f32 * scale];
        // A line of the ground stays between them.
        let size = [s.w, s.h].map(|v| (v as f32 * scale - 3.0).max(12.0));
        el().absolute(at[0] + 1.5, at[1] + 1.5).size(size[0], size[1]).radius(p.corner(6.0))
    };
    let screen = |(i, at): (usize, &Screen)| {
        let by = held.filter(|(name, _)| *name == at.name).map(|(_, by)| *by);
        let row = rows.iter().find(|row| row.name == at.name);
        let name = row.map_or(at.name.clone(), |row| pages::display_name(row, &rows));
        let spot = landing.as_ref().filter(|_| by.is_none()).and_then(|next| next.get(i)).unwrap_or(at);
        let key = safe(&format!("display {}", at.name));
        // Rune doesn't center what it wraps.
        let room = (spot.w as f32 * scale - 3.0 - 2.0 * space::S1).max(0.0);
        let words = lines(&name, room).into_iter().enumerate().map(|(i, line)| {
            text(line).key(format!("name-{i}")).font(type_::CAPTION).color(p.t.text).max_w(room).truncate()
        });
        let words = col().key("name").items_center().a11y_hidden().children(words);
        // Clipped in here: a clip on the display itself would take its focus ring as well.
        let words = rune::row().key("within").w_full().h_full().center().clip_rounded(p.corner(6.0)).child(words);
        let mut one = place(spot)
            .key(key.clone())
            .role("button")
            .label(name)
            .description("The arrow keys move it.")
            .focusable(true)
            .ringed(p, &key)
            .motion(motion::SNAPPY)
            .fill(p.raised)
            .border(p.hair, p.t.card_border)
            .child(words);
        if let Some([dx, dy]) = by {
            // It stays in sight when the pointer leaves the drawing.
            let stay = |by: f32, from: f32, long: f32, room: f32| by.clamp(-from, (room - from - long).max(-from));
            let dx = stay(dx, origin[0] + at.x as f32 * scale, at.w as f32 * scale, width);
            let dy = stay(dy, origin[1] + at.y as f32 * scale, at.h as f32 * scale, HEIGHT);
            one = one.offset(dx, dy).border(2.0, p.accent).shadow(4.0, 12.0, p.t.shadow);
        }
        if busy {
            return one;
        }
        let (all, own, from) = (shown.clone(), at.name.clone(), now.clone());
        let hand = if by.is_some() { Cursor::Grabbing } else { Cursor::Grab };
        let one =
            one.hover(p.t.hover).cursor(hand).on_drag(move |s: &mut AppState, d: &mut rune::Drag, tx| match d.phase {
                rune::Phase::Down => {}
                rune::Phase::Move => {
                    s.held = Some((own.clone(), [d.dx, d.dy]));
                    tx.instant();
                }
                rune::Phase::Up => {
                    let dropped = s.held.take().filter(|_| !d.cancelled());
                    let Some((name, by)) = dropped else { return };
                    let next = arrange::moved(&all, &name, points(by), snap);
                    if next != all {
                        s.arrange(from.clone(), next);
                    }
                }
            });
        let (all, own, from) = (shown.clone(), at.name.clone(), now.clone());
        one.on_key(move |s: &mut AppState, ev: &rune::KeyEvent, _| {
            let way = match ev.key {
                rune::Key::Left => [-1, 0],
                rune::Key::Right => [1, 0],
                rune::Key::Up => [0, -1],
                rune::Key::Down => [0, 1],
                _ => return false,
            };
            if ev.mods != rune::Mods::default() {
                return false;
            }
            if let Some(next) = arrange::stepped(&all, &own, way) {
                s.arrange(from.clone(), next);
            }
            true
        })
    };
    let is_held = |s: &Screen| held.is_some_and(|(name, _)| *name == s.name);
    let (over, mut under): (Vec<_>, Vec<_>) = shown.iter().enumerate().partition(|(_, s)| is_held(s));
    // Tab goes through them from left to right.
    under.sort_by_key(|(_, s)| (s.x, s.y));
    // Where the one that is held goes when it is let go.
    let spot = landing.as_ref().and_then(|next| next.iter().find(|s| is_held(s)));
    let spot = spot.map(|s| place(s).key("landing").fill(p.accent.alpha(0.18)).border(p.hair, p.accent).a11y_hidden());
    let ground = ground
        // One that is dragged farther doesn't cover the words below.
        .clip_rounded(0.0)
        .children(under.into_iter().map(&screen))
        .children(spot)
        .children(over.into_iter().map(&screen));
    let hint = match failed {
        Some(reason) => {
            let words = text(reason.clone()).font(type_::HINT).color(p.danger).truncate();
            told_whole(u, words, "arrangement failed", &reason, type_::HINT).live_region(rune::LiveRegion::Polite)
        }
        None => {
            text("Drag the displays to match how they stand on your desk.").font(type_::HINT).color(p.t.text_secondary)
        }
    };
    Some(framed(u.needs_service("displays-ground", ground), hint))
}

// Device

fn machine(u: &Ui) -> El {
    let p = u.p;
    // Nothing until it is known, or it would show one machine and then another.
    let form = icons::form(u.s.metrics.text(Metric::HardwareForm).unwrap_or_default());
    let drawn = (!u.reading(Metric::HardwareForm)).then(|| icon(form, 28.0).key("glyph").color(p.accent_text));
    let glyph = row()
        .key("machine")
        .size(56.0, 56.0)
        .center()
        .radius(p.corner(radius::CARD))
        .fill(p.t.control_track)
        .a11y_hidden()
        .children(drawn);
    // What is in brackets goes on the second line as a whole.
    let model =
        caption(u, Metric::HardwareModel, shown(u, Metric::HardwareModel)).map(|name| match name.split_once(" (") {
            Some((name, more)) => format!("{name} ({}", more.replace(' ', "\u{a0}")),
            None => name,
        });
    // As much of it as could be read.
    let known = |metric| u.s.metrics.value(metric).map(|value| pages::write(metric, value));
    let kernel = known(Metric::SystemKernel).map(|kernel| format!("Linux {kernel}"));
    let parts: Vec<_> = known(Metric::SystemHostname).into_iter().chain(kernel).collect();
    let whole = parts.join(" · ");
    let system = match u.reading(Metric::SystemHostname) || u.reading(Metric::SystemKernel) {
        true => Some(line(p, "system", None, type_::BODY, p.t.text_secondary, 240.0)),
        false if parts.is_empty() => None,
        false => {
            let system = line(p, "system", Some(whole.clone()), type_::BODY, p.t.text_secondary, 0.0).truncate();
            Some(told_whole(u, system, "system", &whole, type_::BODY))
        }
    };
    let identity = col()
        .key("identity")
        .grow(1.0)
        .min_w(0.0)
        .gap(space::S1)
        .child(line(p, "model", model, type_::HEADING, p.t.text, 180.0).wrap().max_lines(2))
        .children(system);
    // Many names need two lines on a narrow page. The room is there before the name is, or all below would move.
    let hero = row().key("hero").padding(18.0).gap(18.0).center_y().min_h(if u.narrow() { 100.0 } else { 0.0 });
    card(p).key("hero-card").child(hero.child(glyph).child(identity))
}
