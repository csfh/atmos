//! What the settings say of how the desktop looks.

use atmos_protocol::view::Screen;
use serde_json::Value as Json;

use super::SCALE;
use crate::theme::{Paint, Palette};
use crate::ui::kit::Ui;

pub(super) struct Look<'a> {
    pub(super) u: &'a Ui<'a>,
    pub(super) of: &'a Screen,
    /// In the colors of the desktop as atmosd says them, whatever this window is in.
    pub(super) p: Paint,
}

impl<'a> Look<'a> {
    pub(super) fn of(u: &'a Ui<'a>, of: &'a Screen) -> Look<'a> {
        let palette = of.colors.as_ref().map(Palette::of).unwrap_or_default();
        Look { u, of, p: Paint::new(palette, false, 1.0 / u.p.hair) }
    }

    /// A setting as it is, or as it is to be.
    fn setting(&self, name: &str) -> Option<&'a Json> {
        self.u.s.feed.setting(name).or_else(|| self.of.settings.get(name))
    }

    pub(super) fn text(&self, name: &str) -> Option<&'a str> {
        self.setting(name)?.as_str()
    }

    pub(super) fn flag(&self, name: &str) -> Option<bool> {
        self.setting(name)?.as_bool()
    }

    /// The same for a number, also while its slider is moved.
    pub(super) fn number(&self, name: &str) -> f32 {
        let moved = self.u.s.moved_of(name);
        moved.or_else(|| self.setting(name)?.as_f64()).unwrap_or(0.0).max(0.0) as f32
    }

    /// The length that a setting says, as large as the drawing has it.
    pub(super) fn length(&self, name: &str) -> f32 {
        self.number(name) * SCALE
    }

    /// The edge that the bar is at.
    pub(super) fn position(&self) -> &'a str {
        self.text("bar.position").unwrap_or("top")
    }

    /// Whether the bar goes along a side.
    pub(super) fn is_upright(&self) -> bool {
        matches!(self.position(), "left" | "right")
    }

    /// How thick the bar is, which is nothing if there is none.
    pub(super) fn bar(&self) -> Option<f32> {
        let thick = if self.is_upright() { "bar.width" } else { "bar.height" };
        (self.flag("bar.visible") != Some(false)).then(|| self.length(thick))
    }

    /// Whether what is behind something clear is as sharp as if nothing were before it.
    pub(super) fn is_sharp(&self) -> bool {
        self.flag("windows.blur") == Some(false)
    }
}
