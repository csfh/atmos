//! The sections of a page, and what stands in them.

use std::rc::Rc;

use atmos_protocol::view::Kind;
use rune::tok::space;
use rune::{El, col};

use super::actions::action;
use super::cards::cards;
use super::links::{link_row, wellness_row};
use super::lists::{entries, unfilled};
use super::settings::setting;
use crate::feed::{Drawn, Item, Section};
use crate::state::{AppState, section_key};
use crate::ui::kit::{Ui, block, makes_way, note_row, rows_between};
use crate::ui::{charts, drawings};

/// Nothing where its lists have nothing to show.
pub(super) fn section(u: &Ui, section: &Section) -> Option<El> {
    let mut body = Body::new(u);
    for item in &section.items {
        body.add(item);
    }
    body.close();
    body.close_charts();
    if body.shown.is_empty() {
        return None;
    }
    let shown = col().key("body").w_full().gap(space::S3).children(body.shown.into_iter().map(makes_way));
    let own = section.title.clone();
    let shown = shown.on_hover_change(move |s: &mut AppState, inside, _| {
        s.still.over = inside.then(|| own.clone());
        s.hold_rows();
    });
    // For a list it is the title above it that is marked, not whatever happens to come first.
    let sought = section.items.iter().any(|item| item.kind == Kind::List && u.s.arrival.seeks(&item.key));
    Some(makes_way(block(u.p, &section_key(&section.title), (&section.title, sought), body.aside, shown)))
}

/// What a section shows, as far as it is built.
struct Body<'a> {
    u: &'a Ui<'a>,
    shown: Vec<El>,
    /// Rows gather in a card until something is drawn on the page itself.
    gathered: Vec<El>,
    /// Charts, until something else follows.
    charted: Vec<El>,
    /// What stands beside the title.
    aside: Option<El>,
    /// There was a list, or one with a card for each of its rows.
    listed: bool,
    carded: bool,
}

impl<'a> Body<'a> {
    fn new(u: &'a Ui<'a>) -> Body<'a> {
        Body { u, shown: vec![], gathered: vec![], charted: vec![], aside: None, listed: false, carded: false }
    }

    /// Ends the card that rows have gathered in.
    fn close(&mut self) {
        if !self.gathered.is_empty() {
            let lines = self.u.lines.take();
            let card = rows_between(self.u.p, std::mem::take(&mut self.gathered), &lines);
            self.shown.push(card.key(format!("card-{}", self.shown.len())));
        }
    }

    fn close_charts(&mut self) {
        if !self.charted.is_empty() {
            self.shown.push(charts::together(self.u, std::mem::take(&mut self.charted)));
        }
    }

    /// Shows something on the page itself.
    fn alone(&mut self, e: impl IntoIterator<Item = El>) {
        self.close();
        self.shown.extend(e);
    }

    fn add(&mut self, item: &Rc<Item>) {
        let u = self.u;
        if item.kind == Kind::Chart {
            self.close();
            self.charted.extend(charts::chart(u, item));
            return;
        }
        if matches!(item.drawn, Drawn::Span(_)) {
            self.aside = drawings::draw(u, item);
            return;
        }
        self.close_charts();
        match item.kind {
            // Charts and displays have a card each, so what is said of all of them stands on the page itself.
            Kind::Note if self.aside.is_some() || self.carded => {
                self.alone([note_row(u.p, &item.key, &item.label).px(space::S1).py(0.0)]);
            }
            Kind::Note => self.gather(item, note_row(u.p, &item.key, &item.label)),
            Kind::Link => self.gather(item, link_row(u, item)),
            Kind::Button => self.gather(item, action(u, item)),
            Kind::Setting | Kind::Reading => self.gather(item, setting(u, item)),
            Kind::List => self.add_list(item),
            Kind::Drawing => self.add_drawing(item),
            Kind::Chart => {}
        }
    }

    fn add_list(&mut self, item: &Rc<Item>) {
        self.listed = true;
        if item.list.as_ref().is_some_and(|list| list.cards) {
            self.alone(cards(self.u, item));
            self.carded = true;
        } else if let Some(nothing) = unfilled(self.u, item) {
            self.alone([nothing]);
        } else {
            self.gathered.extend(entries(self.u, item));
        }
    }

    fn add_drawing(&mut self, item: &Rc<Item>) {
        match &item.drawn {
            Drawn::Wellness(of) => self.gather(item, wellness_row(self.u, of)),
            // The accents are a drawing that sits in a row.
            Drawn::Accents(_) => {
                if let Some(row) = drawings::draw(self.u, item) {
                    self.gather(item, row);
                }
            }
            of => {
                if let Drawn::Themes(all) = of {
                    self.aside = drawings::shades(self.u, &item.key, all);
                }
                self.alone(drawings::draw(self.u, item));
            }
        }
    }

    /// Adds the row of an item to the card, marked if a search has led to it. One `below` a list notes that the
    /// pointer is on it: the list above it may grow at any time, and has buttons of its own.
    fn gather(&mut self, item: &Item, row: El) {
        let leads = |key: &String| self.u.s.arrival.seeks(key);
        let sought = leads(&item.key) || item.drawn.keys().into_iter().any(|key| self.u.s.arrival.seeks(key));
        let row = if sought || item.stands_for.iter().any(leads) { row.fill(self.u.p.selected) } else { row };
        let key = item.key.clone();
        self.gathered.push(if self.listed {
            row.on_hover_change(move |s: &mut AppState, inside, _| {
                s.still.over_row = inside.then(|| key.clone());
                s.hold_rows();
            })
        } else {
            row
        });
    }
}
