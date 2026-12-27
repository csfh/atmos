//! The meters on the Home page.

use rune::tok::space;
use rune::{El, el};

use super::{caption, read, shown};
use crate::hub::Hub;
use crate::metrics::{DisksMountedRow, Metric, storage, whole};
use crate::pages::{self, Found};
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::kit::{TILE_PAD, Ui, charge_meter, grid, meter, sparkline, stat_tile};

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

pub(super) fn vitals(u: &Ui) -> El {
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
    let threads = s.metrics.number(Metric::CpuThreads).map(|n| format!("{load} · {n} threads"));
    let load = fitting(format!("{load} · {runs_on}"), threads.map_or(load.clone(), |threads| fitting(threads, load)));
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
            Some(format!("Free of {}", whole(&storage(disk.size)))),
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
                sparkline(p, "Recent processor usage", &s.charts.recent, HEIGHT),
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
