//! The names of the lines of a chart, with their values for now.

use atmos_protocol::view::Kind;
use rune::tok::space;
use rune::{El, col, el, row, text};

use super::beside_each_other;
use super::card::{CARD_PAD, Chart};
use crate::memory::{Room, room_key};
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::kit::skeleton_line;

/// Room for `AMD Radeon RX 6900 XT hot spot 48 °C` and its dot.
const COLUMN: f32 = 250.0;

/// No chart has more lines than this.
const MOST: usize = 4;

impl Chart<'_> {
    /// None where there is only one line. While they are read there is room for as many as there will be.
    pub(super) fn legend(&self) -> Option<El> {
        let columns = self.columns();
        let legend = col().key("legend").w_full().gap(space::S1);
        if self.is_reading() {
            let names = self.expected();
            let line = |i| skeleton_line(self.u.p, &format!("line-{i}"), type_::HINT, 200.0);
            return (names > 0).then(|| legend.a11y_hidden().children((0..names.div_ceil(columns)).map(line)));
        }
        if self.is_single() {
            return None;
        }
        let mut names: Vec<El> = (0..self.lines().len()).map(|i| self.named(i)).collect();
        if !names.len().is_multiple_of(columns) {
            names.push(el().key("none").w(0.0).grow(1.0));
        }
        let mut names = names.into_iter();
        let rows = (0..names.len() / columns)
            .map(|i| row().key(format!("row-{i}")).w_full().gap(space::S3).children(names.by_ref().take(columns)));
        Some(legend.children(rows.collect::<Vec<_>>()))
    }

    /// How many names there will be: as many as the last time, or else as many as have a value now.
    fn expected(&self) -> usize {
        let last = self.u.s.memory.room(self.u.s.active_hub, &self.item.key).map(|room| room.rows);
        last.unwrap_or(if self.now.len() > 1 { self.now.len().min(MOST) } else { 0 })
    }

    /// Names start below each other, in two columns where the longest fit into them.
    fn columns(&self) -> usize {
        let charts = beside_each_other(self.u) as f32;
        let width = (self.u.page - (charts - 1.0) * space::S3) / charts;
        if (width - 2.0 * CARD_PAD - space::S3) / 2.0 >= COLUMN { 2 } else { 1 }
    }

    fn named(&self, i: usize) -> El {
        let (name, p) = (&*self.lines()[i].name, self.u.p);
        row()
            .key(format!("line-{i}"))
            .w(0.0)
            .grow(1.0)
            .gap(6.0)
            .center_y()
            .child(self.dot(self.color(i)).a11y_hidden())
            .child(text(name).key("name").font(type_::HINT).color(p.t.text_secondary).shrink().truncate())
            .child(text(self.latest(name)).key("value").font(type_::VALUE).color(p.t.text))
    }
}

/// The room of the legends on the open page, in names, and what they are remembered by. A chart that isn't read yet has
/// none.
pub fn legends(s: &AppState) -> Vec<(String, Room)> {
    let charts = s.feed.items().filter(|item| item.kind == Kind::Chart);
    let legend = |lines: usize| Room { rows: if lines > 1 { lines } else { 0 }, ..Room::default() };
    let room = charts.filter_map(|item| {
        let plot = s.feed.chart(&item.metric)?;
        Some((room_key(s.active_hub, &item.key), legend(plot.lines.len())))
    });
    room.collect()
}
