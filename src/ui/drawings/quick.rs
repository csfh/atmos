//! The switches that are needed most often, each as large as a tile.

use atmos_protocol::view::Tile;
use rune::{El, Icon};

use crate::state::AppState;
use crate::ui::icons;
use crate::ui::kit::{Ringed, Ui, grid, switchable, tile};

pub(super) fn quick(u: &Ui, tiles: &[Tile]) -> El {
    grid("quick", u.columns(3, 2), tiles.iter().map(|of| one(u, of)))
}

fn glyph(of: &Tile, on: bool) -> &'static Icon {
    match &*of.setting {
        "appearance.dark" => &icons::MOON,
        "displays.night_light" => &icons::SUN,
        "notifications.do_not_disturb" => &icons::NOTIFICATIONS,
        "network.wifi" => &icons::NETWORK,
        "bluetooth.powered" => &icons::BLUETOOTH,
        // The sound waves would say the opposite.
        "audio.muted" if on => &icons::MUTED,
        "audio.muted" => &icons::SOUND,
        _ => &icons::HOME,
    }
}

fn one(u: &Ui, of: &Tile) -> El {
    let (key, label) = (format!("quick {}", of.setting), &*of.label);
    if u.awaits(of.reading) {
        return tile(u, &key, glyph(of, false), label, false, None).role("group").label(format!("{label}: being read"));
    }
    let Some(switch) = &of.switch else {
        let says = format!("{label}: {}", of.says);
        return tile(u, &key, glyph(of, false), label, false, Some(&of.says)).role("group").label(says);
    };
    let (on, _) = u.s.feed.flipped(switch);
    // What there is to say of it may not be so any more once it is flipped.
    let more = Some(&*of.says).filter(|_| of.more && on == switch.on);
    let more = u.s.feed.work(&of.setting).and_then(|work| work.trouble()).or(more);
    let state = more.unwrap_or(if on { "On" } else { "Off" });
    // That it is on or off is told of any switch.
    let shown = tile(u, &key, glyph(of, on), label, on, Some(state)).description(more.unwrap_or_default());
    let flips = switch.clone();
    let shown = switchable(shown, u.p, label, on, move |s: &mut AppState| s.flip(&flips));
    u.needs_service(&key, shown.ringed(u.p, &key).press_scale(0.98))
}
