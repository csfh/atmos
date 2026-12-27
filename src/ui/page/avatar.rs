//! The picture of the account.

use rune::{El, SurfaceFit, icon, row};

use crate::feed::Picture;
use crate::ui::icons;
use crate::ui::kit::Ui;

/// The picture in a file, with somebody in its place while there is none that can be drawn. And whether there
/// is one that can't.
pub(super) fn avatar(u: &Ui, file: &str) -> (El, bool) {
    const SIZE: f32 = 36.0;
    let picture = (!file.is_empty()).then(|| u.s.feed.picture(file));
    let circle = row().key("picture").size(SIZE, SIZE).center().radius(SIZE / 2.0);
    let drawn = match &picture {
        // Without a line around it, one with a pale edge would run into the card.
        Some(Picture::There(image)) => circle
            .role("image")
            .label("Your picture")
            .pixels_fit(image.pixels(), SurfaceFit::Fill)
            .border(u.p.hair, u.p.t.card_border),
        _ => circle
            .fill(u.p.t.control_track)
            .child(icon(&icons::ACCOUNTS, 18.0).key("nobody").color(u.p.t.text_secondary))
            .a11y_hidden(),
    };
    (drawn, matches!(picture, Some(Picture::Missing)))
}
