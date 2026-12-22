use rune::tok::space;
use rune::{Cx, El, col, el, row, text};

use crate::metrics::{Metric, State};
use crate::state::{AppState, Hub};
use crate::theme::{Paint, type_};
use crate::ui::components::{
    action_row, block, button, card, columns, gigabytes, grid, history_chart, link_row, meter, meter_row, metric_row,
    metric_tile, page, section,
    sparkline, stat_tile, thread_bars, toggle_row, toggle_tile, unreported_row, value_row,
};
use crate::ui::icons;

const UNKNOWN: &str = "—";
const OFFLINE: &str = "Start atmosd to see this";

fn refresh(s: &mut AppState) {
    crate::backend::refresh_live(s);
    let connected = s.backend_connected;
    s.set_status(if connected { "Refreshed" } else { "atmosd did not answer" });
}

fn percent(ratio: f32) -> String {
    format!("{:.0}%", ratio * 100.0)
}

/// Load, memory and uptime. Without atmosd there are no readings, so the tiles say so rather
/// than show the defaults in `AppState`.
fn vitals(s: &AppState, p: Paint, spark: f32) -> El {
    let live = &s.live;
    let tiles = if s.backend_connected {
        [
            stat_tile(
                p,
                "vital-load",
                "Processor load",
                percent(live.load_ratio()),
                &format!("{:.2} of {} threads", live.load1, live.cpu_cores),
                Some(sparkline(p, "Recent processor load", &s.history.load, spark)),
            ),
            stat_tile(
                p,
                "vital-memory",
                "Memory",
                percent(live.mem_ratio()),
                &format!("{} of {}", gigabytes(live.mem_used_mb), gigabytes(live.mem_total_mb)),
                Some(el().key("mid").h(spark).w_full().center_y().child(meter(p, "Memory in use", live.mem_ratio()))),
            ),
            stat_tile(
                p,
                "vital-uptime",
                "Uptime",
                live.uptime_label(),
                s.host.kernel_release(),
                Some(
                    row().key("host").h(spark).items_end().child(
                        text(s.host.hostname.clone()).key("hostname").font(type_::BODY).color(p.t.text).shrink().truncate(),
                    ),
                ),
            ),
        ]
    } else {
        [("vital-load", "Processor load"), ("vital-memory", "Memory"), ("vital-uptime", "Uptime")]
            .map(|(key, label)| stat_tile(p, key, label, UNKNOWN, OFFLINE, Some(el().key("space").h(spark))))
    };
    grid("vitals", 3, tiles)
}

pub fn home(s: &AppState, p: Paint, cx: &Cx<AppState>) -> El {
    let set = &s.settings;
    let quick = [
        toggle_tile(p, "home-dark", &icons::MOON, "Dark mode", set.dark_mode, flip!(dark_mode, "darkMode")),
        toggle_tile(p, "home-night", &icons::SUN, "Night light", set.night_light, flip!(night_light, "nightLight")),
        toggle_tile(p, "home-dnd", &icons::NOTIFICATIONS, "Do Not Disturb", set.dnd, flip!(dnd, "dnd")),
        toggle_tile(p, "home-wifi", &icons::NETWORK, "Wi-Fi", set.wifi_enabled, flip!(wifi_enabled, "wifiEnabled")),
        metric_tile(p, s, "home-bluetooth", &icons::BLUETOOTH, "Bluetooth", Metric::BluetoothPowered),
        metric_tile(p, s, "home-mute", &icons::SOUND, "Mute", Metric::AudioMuted),
    ];
    let mut sections = vec![
        block(p, "home-vitals", "This machine", vitals(s, p, 34.0)),
        block(p, "home-quick", "Quick settings", grid("quick", columns(cx, 3, 2), quick)),
    ];
    if !s.favorites.is_empty() {
        let rows = s.favorites.iter().map(|&hub| link_row(p, hub)).collect();
        sections.push(section(p, "home-favorites", "Favorites", rows));
    }
    page(p, Hub::Home, sections)
}

pub fn monitor(s: &AppState, p: Paint) -> El {
    let now = block(p, "mon-now", "Now", vitals(s, p, 44.0));
    if !s.backend_connected {
        let retry = action_row(p, "mon-retry", "atmosd is not running", "Live readings come from it.", "Try again", refresh);
        return page(p, Hub::Monitor, [now, section(p, "mon-offline", "Sampling", vec![retry])]);
    }

    let live = &s.live;
    let cores = live.cpu_cores.max(1) as f32;
    let averages = [("mon-l1", "1 minute", live.load1), ("mon-l5", "5 minutes", live.load5), ("mon-l15", "15 minutes", live.load15)]
        .map(|(key, label, v)| meter_row(p, key, label, format!("{v:.2}"), v as f32 / cores));

    page(
        p,
        Hub::Monitor,
        [
            now,
            block(p, "mon-threads", "Processor threads", threads(s, p)),
            block(p, "mon-day", "Processor, last 24 hours", day(s, p)),
            section(p, "mon-averages", "Load average", averages.into()),
            block(p, "mon-memory", "Memory", memory(s, p)),
            section(p, "mon-history", "History", vec![collecting(s, p)]),
            row().key("mon-actions").w_full().justify_end().child(button(p, "mon-refresh", "Refresh now", refresh)),
        ],
    )
}

/// How busy each thread is. The bars keep their place while the first reading is on its way.
fn threads(s: &AppState, p: Paint) -> El {
    let usage = s.metrics.get(Metric::CpuThreadUsage);
    let bars = match usage.by_number() {
        threads if threads.is_empty() => (0..s.live.cpu_cores).map(|n| (n, 0.0)).collect(),
        threads => threads,
    };
    let reason = || usage.reason.as_deref().unwrap_or("atmosd gave no reason");
    let caption = match usage.state {
        State::Pending => "Taking the first reading".to_string(),
        State::Ok => match s.metrics.get(Metric::CpuUsage).value() {
            Some(total) => format!("{} in use across {} threads", Metric::CpuUsage.format(total), bars.len()),
            None => format!("{} threads", bars.len()),
        },
        State::Stale => format!("Not updating: {}", reason()),
        State::Unavailable | State::Denied | State::Failed => format!("Not available: {}", reason()),
    };
    card(p)
        .key("card")
        .padding(14.0)
        .gap(10.0)
        .child(thread_bars(p, &bars, usage.state == State::Ok))
        .child(text(caption).key("caption").font(type_::HINT).color(p.t.text_secondary).wrap())
}

/// Processor usage as atmosd recorded it, whether or not a window was open.
fn day(s: &AppState, p: Paint) -> El {
    const HEIGHT: f32 = 64.0;
    let (chart, caption) = match s.metrics.history(Metric::CpuUsage) {
        Some(Ok(history)) => {
            let recorded = history.points.values().any(|points| !points.is_empty());
            (
                history_chart(p, "Processor usage over the last 24 hours", history, "", HEIGHT),
                if recorded { "Average, with the highest shaded" } else { "Nothing recorded yet" }.to_string(),
            )
        }
        unread => (
            el().key("chart").w_full().h(HEIGHT).radius(3.0).fill(p.t.control_track).a11y_hidden(),
            unread.and_then(Result::err).map_or("Reading".into(), |reason| format!("Not available: {reason}")),
        ),
    };
    let mark = |key: &'static str, label: &str| text(label).key(key).font(type_::CAPTION).color(p.t.text_secondary);
    card(p)
        .key("card")
        .padding(14.0)
        .gap(6.0)
        .child(chart)
        .child(
            row()
                .key("axis")
                .w_full()
                .justify_between()
                .child(mark("from", "24 hours ago"))
                .child(mark("to", "Now")),
        )
        .child(text(caption).key("caption").font(type_::HINT).color(p.t.text_secondary).wrap())
}

/// Pauses collecting. atmosd keeps running either way, and open pages stay live.
fn collecting(s: &AppState, p: Paint) -> El {
    let now = s.metrics.get(Metric::HistoryCollecting);
    match (now.state, now.flag()) {
        (State::Ok, Some(on)) => toggle_row(
            p,
            "mon-collect",
            "Collect in the background",
            "Records history while Atmos is closed. Pausing leaves a gap; open pages stay live.",
            on,
            |s: &mut AppState| {
                let on = s.metrics.get(Metric::HistoryCollecting).flag() == Some(true);
                s.metrics.collect(!on);
            },
        ),
        _ => metric_row(p, s, "mon-collect", "Collect in the background", Metric::HistoryCollecting),
    }
}

/// Used against available, drawn to scale.
fn memory(s: &AppState, p: Paint) -> El {
    let live = &s.live;
    let entry = |key: &'static str, color, label: &str, mb: u64| {
        row()
            .key(key)
            .gap(6.0)
            .center_y()
            .child(el().key("dot").size(8.0, 8.0).radius(2.0).fill(color).a11y_hidden())
            .child(text(label).key("label").font(type_::HINT).color(p.t.text_secondary))
            .child(text(gigabytes(mb)).key("value").font(type_::VALUE).color(p.t.text))
    };
    card(p)
        .key("card")
        .padding(14.0)
        .gap(space::S3)
        .child(
            el().key("bar")
                .w_full()
                .h(14.0)
                .radius(4.0)
                .fill(p.t.control_track)
                .clip_rounded(4.0)
                .child(el().key("used").w_frac(live.mem_ratio()).h(14.0).fill(p.level(live.mem_ratio()))),
        )
        .child(
            row()
                .key("legend")
                .gap(space::S6)
                .flex_wrap()
                .child(entry("used", p.level(live.mem_ratio()), "In use", live.mem_used_mb))
                .child(entry("available", p.t.control_off, "Available", live.mem_avail_mb))
                .child(entry("total", p.t.text_secondary, "Fitted", live.mem_total_mb)),
        )
}

pub fn sentinel(p: Paint) -> El {
    page(
        p,
        Hub::Sentinel,
        [section(
            p,
            "sent-status",
            "Watchers",
            vec![
                unreported_row(p, "sent-heavy", "Heavy processes"),
                unreported_row(p, "sent-ports", "Listening ports"),
            ],
        )],
    )
}

pub fn favorites(s: &AppState, p: Paint) -> El {
    let rows = if s.favorites.is_empty() {
        vec![value_row(p, "fav-empty", "No favorites yet", "Press the star on any page")]
    } else {
        s.favorites.iter().map(|&hub| link_row(p, hub)).collect()
    };
    page(p, Hub::Favorites, [col().key("fav").w_full().child(section(p, "fav-list", "Pinned", rows))])
}
