//! Per-frame upkeep: the sidebar follows the open hub, and the vitals stay current while a hub
//! that shows them is open.

use std::time::Duration;

use rune::Tx;

use crate::backend;
use crate::metrics::{Chart, Metric};
use crate::state::{AppState, Hub};

const INTERVAL: f64 = 2.0;
/// While atmosd is not answering, try less often.
const RETRY: f64 = 10.0;

/// The metrics a hub shows. atmosd reads them only while the hub is open.
fn shown_on(hub: Hub) -> &'static [Metric] {
    match hub {
        Hub::Home => &[Metric::BluetoothPowered, Metric::AudioMuted],
        Hub::Monitor => &[Metric::CpuThreadUsage, Metric::CpuUsage, Metric::HistoryCollecting],
        Hub::Sound => &[Metric::AudioVolume, Metric::AudioMuted, Metric::AudioMicrophoneMuted],
        Hub::Hardware => &[Metric::HardwareModel, Metric::HardwareBios],
        Hub::Network => &[Metric::BluetoothPowered],
        Hub::Bluetooth => &[Metric::BluetoothPowered, Metric::BluetoothDevices],
        Hub::Power | Hub::Profiles => &[Metric::PowerProfile],
        _ => &[],
    }
}

/// A day in five-minute steps.
static CPU_DAY: Chart = Chart { metric: Metric::CpuUsage, span_ms: 24 * 60 * 60 * 1000, points: 288 };

/// Rune's poll hook: takes in what atmosd pushed, samples on `clock`, and reports whether the view
/// changed. Only Home and Monitor ask for wake-ups, so the window stays idle on the others.
pub fn poll(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    if s.revealed != Some(s.active_hub) {
        s.revealed = Some(s.active_hub);
        tx.scroll_into_view(format!("nav-{}", s.active_hub.slug()));
    }
    s.metrics.watch(shown_on(s.active_hub));
    s.metrics.follow_chart((s.active_hub == Hub::Monitor).then_some(&CPU_DAY), clock);
    let pushed = s.metrics.receive();
    sample(s, clock, tx) || pushed
}

fn sample(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    if !matches!(s.active_hub, Hub::Home | Hub::Monitor) {
        return false;
    }
    let due = s.next_sample - clock;
    if due > 0.0 {
        tx.wake_after(Duration::from_secs_f64(due));
        return false;
    }
    // `init` has just loaded everything on the first frame.
    let first = s.next_sample == 0.0 && clock < INTERVAL;
    if !first {
        backend::refresh_live(s);
    }
    let wait = if s.backend_connected { INTERVAL } else { RETRY };
    s.next_sample = clock + wait;
    tx.wake_after(Duration::from_secs_f64(wait));
    !first
}
