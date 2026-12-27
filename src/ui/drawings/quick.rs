//! The switches on the Home page.

use rune::El;

use super::UNKNOWN;
use crate::metrics::{BluetoothDevicesRow, Metric, Value};
use crate::phrases::sentence;
use crate::state::AppState;
use crate::ui::icons;
use crate::ui::kit::{Ringed, Ui, grid, tile};
use crate::ui::page::remark;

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

pub(super) fn quick(u: &Ui) -> El {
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
            Some(crate::metrics::Work::Failed(reason, _)) => Some(sentence(reason)),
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
