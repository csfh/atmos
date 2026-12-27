//! The parts of a page that are more than a row.

mod accents;
mod arrangement;
mod choice;
mod desktop;
mod favorites;
mod gallery;
mod ground;
mod icon_sets;
mod in_sight;
mod machine;
mod memory;
mod miniature;
mod quick;
mod shades;
mod span;
mod themes;
mod threads;
mod vitals;
mod wallpapers;

use atmos_protocol::view::Said;
use rune::tok::TextStyle;
use rune::{Color, El, text};

pub use shades::shades;

use crate::feed::{Drawn, Item};
use crate::theme::Paint;
use crate::ui::kit::{Ui, skeleton_line};
use crate::ui::page::wellness_row;

/// None where there is nothing to see.
pub fn draw(u: &Ui, item: &Item) -> Option<El> {
    Some(match &item.drawn {
        Drawn::Nothing | Drawn::Now(_) => return None,
        Drawn::Vitals(all) => vitals::vitals(u, all),
        // A row of the page.
        Drawn::Wellness(of) => wellness_row(u, of),
        Drawn::Quick(tiles) => quick::quick(u, tiles),
        Drawn::Favorites => favorites::favorites(u),
        Drawn::Threads(of) => threads::threads(u, of),
        Drawn::Memory(of) => memory::memory(u, of),
        Drawn::Desktop(of) => desktop::desktop(u, of),
        Drawn::Themes(all) => themes::themes(u, &item.key, all),
        Drawn::Wallpapers(all) => wallpapers::wallpapers(u, &item.key, all),
        Drawn::IconSets(all) => icon_sets::icon_sets(u, &item.key, all),
        Drawn::Accents(all) => accents::accents(u, &item.key, all),
        Drawn::Machine(of) => machine::machine(u, of),
        Drawn::Arrangement(of) => return arrangement::arrangement(u, &item.key, of),
        Drawn::Span(pick) => span::span(u, pick),
    })
}

/// In place of a number that isn't known, and of words.
const UNKNOWN: &str = "–";
const UNREAD: &str = "Couldn't be read";

/// What a reading says, or None while it is still to come. If it doesn't, for lack of an atmosd, it is `without`.
fn told<'a>(u: &Ui, of: &'a Said, without: &'a str) -> Option<&'a str> {
    if of.reading { u.s.alone().then_some(without) } else { Some(&of.says) }
}

/// `said` in `font`, or a placeholder `w` wide in its place.
fn line(p: Paint, key: &str, said: Option<&str>, font: TextStyle, color: Color, w: f32) -> El {
    match said {
        None => skeleton_line(p, key, font, w),
        Some(said) => text(said).key(key).font(font).color(color),
    }
}
