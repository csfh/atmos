//! The ground on which the displays are drawn, and moved.

use atmos_protocol::view::{Ground, Placed};
use rune::tok::{motion, space};
use rune::{Cursor, Drag, El, Key, KeyEvent, Mods, Phase, col, el, row, text};

use crate::state::{AppState, Held, safe};
use crate::theme::type_;
use crate::ui::kit::{Ringed, Ui};

pub(super) const HEIGHT: f32 = 240.0;

/// What stays free around them, wherever one goes.
const EDGE: f32 = 8.0;

/// How near an edge has to be to another to line up with it.
const SNAP: f32 = 8.0;

pub(super) struct Drawing<'a> {
    u: &'a Ui<'a>,
    shown: &'a [Placed],
    /// They are on their way to where they are drawn.
    busy: bool,
    /// Where on the ground their origin is, and how large they are of what they are.
    origin: [f32; 2],
    scale: f32,
    /// The one that is dragged.
    held: Option<&'a Held>,
    /// How all would be if it were let go, seen from the first of the others.
    landing: Option<Vec<Placed>>,
}

/// The middle of all of them, across and down.
fn middle(all: &[Placed]) -> [f32; 2] {
    let half = |ends: &dyn Fn(&Placed) -> (i64, i64)| {
        let least = all.iter().map(|one| ends(one).0).min().unwrap_or_default();
        let most = all.iter().map(|one| ends(one).0 + ends(one).1).max().unwrap_or_default();
        (least + most) as f32 / 2.0
    };
    [half(&|one| (one.x, one.w)), half(&|one| (one.y, one.h))]
}

/// Where all would be, with the first of those that stay at the place that it has.
fn seen_from_the_others(shown: &[Placed], next: &[Placed], held: &str) -> Vec<Placed> {
    let stays = |was: &&Placed| was.name != held;
    let of = |was: &Placed| next.iter().find(|is| is.name == was.name).map(|is| (was.x - is.x, was.y - is.y));
    let (x, y) = shown.iter().find(stays).and_then(of).unwrap_or_default();
    next.iter().map(|one| Placed { x: one.x + x, y: one.y + y, ..one.clone() }).collect()
}

impl<'a> Drawing<'a> {
    pub(super) fn new(u: &'a Ui<'a>, of: &Ground, shown: &'a [Placed]) -> Drawing<'a> {
        let busy = u.s.feed.is_busy(&of.tells);
        let [x, y] = middle(shown);
        let reach = [of.reach.x, of.reach.y].map(|far| far.max(1) as f32);
        let scale = ((u.page / 2.0 - EDGE) / reach[0]).min((HEIGHT / 2.0 - EDGE) / reach[1]);
        let origin = [u.page / 2.0 - x * scale, HEIGHT / 2.0 - y * scale];
        let is_there = |held: &&Held| !busy && shown.iter().any(|one| one.name == held.name);
        let held = u.s.hand.held.as_ref().filter(is_there);
        let landing = held.zip(u.s.feed.moved());
        let landing = landing.map(|(held, moved)| seen_from_the_others(shown, &moved.displays, &held.name));
        Drawing { u, shown, busy, origin, scale, held, landing }
    }

    fn is_held(&self, one: &Placed) -> bool {
        self.held.is_some_and(|held| held.name == one.name)
    }

    /// Where this one goes if the one that is held is let go.
    fn landed(&self, one: &Placed) -> Option<&Placed> {
        self.landing.as_ref()?.iter().find(|next| next.name == one.name)
    }

    /// All that is on it, what lies above others last.
    pub(super) fn screens(&self) -> Vec<El> {
        let p = self.u.p;
        let (over, mut under): (Vec<_>, Vec<_>) = self.shown.iter().partition(|one| self.is_held(one));
        // Tab goes through them from left to right.
        under.sort_by_key(|one| (one.x, one.y));
        let spot = over.first().and_then(|held| self.landed(held));
        let spot = spot
            .map(|at| self.place(at).key("landing").fill(p.accent.alpha(0.18)).border(p.hair, p.accent).a11y_hidden());
        let under = under.into_iter().map(|one| self.screen(one));
        under.chain(spot).chain(over.into_iter().map(|one| self.screen(one))).collect()
    }

    fn place(&self, at: &Placed) -> El {
        let from = [self.origin[0] + at.x as f32 * self.scale, self.origin[1] + at.y as f32 * self.scale];
        // A line of the ground stays between them.
        let size = [at.w, at.h].map(|v| (v as f32 * self.scale - 3.0).max(12.0));
        el().absolute(from[0] + 1.5, from[1] + 1.5).size(size[0], size[1]).radius(self.u.p.corner(6.0))
    }

    fn screen(&self, one: &Placed) -> El {
        let p = self.u.p;
        let held = self.held.filter(|held| held.name == one.name);
        // While one is held the others show how they will be.
        let at = self.landed(one).filter(|_| held.is_none()).unwrap_or(one);
        let key = safe(&format!("display {}", one.name));
        let screen = self
            .place(at)
            .key(&*key)
            .role("button")
            .label(&*one.called)
            .description("The arrow keys move it.")
            .focusable(true)
            .ringed(p, &key)
            .motion(motion::SNAPPY)
            .fill(p.raised)
            .border(p.hair, p.t.card_border)
            .child(self.words(at));
        let screen = match held {
            Some(held) => self.lifted(screen, one, held),
            None => screen,
        };
        if self.busy { screen } else { self.movable(screen, one, held.is_some()) }
    }

    /// The one that is held, where the pointer has it. It stays in sight when that leaves the ground.
    fn lifted(&self, screen: El, one: &Placed, held: &Held) -> El {
        let stay = |by: i64, origin: f32, [from, long]: [i64; 2], room: f32| {
            let [by, from, long] = [by, from, long].map(|v| v as f32 * self.scale);
            let from = origin + from;
            by.clamp(-from, (room - from - long).max(-from))
        };
        let dx = stay(held.by[0], self.origin[0], [one.x, one.w], self.u.page);
        let dy = stay(held.by[1], self.origin[1], [one.y, one.h], HEIGHT);
        let screen = screen.offset(dx, dy);
        if held.dropped { screen } else { screen.border(2.0, self.u.p.accent).shadow(4.0, 12.0, self.u.p.t.shadow) }
    }

    /// The name of a display, in the middle of it.
    fn words(&self, at: &Placed) -> El {
        let p = self.u.p;
        // Rune doesn't center what it wraps.
        let room = (at.w as f32 * self.scale - 3.0 - 2.0 * space::S1).max(0.0);
        let words = lines(&at.called, room).into_iter().enumerate().map(|(i, line)| {
            text(line).key(format!("name-{i}")).font(type_::CAPTION).color(p.t.text).max_w(room).truncate()
        });
        let words = col().key("name").items_center().a11y_hidden().children(words);
        // Clipped in here: a clip on the display itself would take its focus ring as well.
        row().key("within").w_full().h_full().center().clip_rounded(p.corner(6.0)).child(words)
    }

    /// Lets the pointer drag it and the arrow keys move it.
    fn movable(&self, screen: El, one: &Placed, held: bool) -> El {
        // How the displays measure what the pointer goes.
        let scale = self.scale * self.u.zoom;
        let name = one.name.clone();
        let hand = if held { Cursor::Grabbing } else { Cursor::Grab };
        let screen = screen.hover(self.u.p.t.hover).cursor(hand);
        let screen = screen.on_drag(move |s: &mut AppState, d: &mut Drag, tx| match d.phase {
            Phase::Down => {}
            Phase::Move => {
                let by = [d.dx, d.dy].map(|v| (v / scale).round() as i64);
                s.hold_display(&name, by, (SNAP / scale) as i64);
                tx.instant();
            }
            Phase::Up if d.cancelled() => s.release_display(),
            Phase::Up => s.drop_display(),
        });
        let name = one.name.clone();
        screen.on_key(move |s: &mut AppState, ev: &KeyEvent, _| {
            let way = match ev.key {
                Key::Left => [-1, 0],
                Key::Right => [1, 0],
                Key::Up => [0, -1],
                Key::Down => [0, 1],
                _ => return false,
            };
            if ev.mods != Mods::default() {
                return false;
            }
            s.step_display(&name, way);
            true
        })
    }
}

/// Words in as many lines as they need to be no wider than `room`.
fn lines(words: &str, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split(' ') {
        match lines.last_mut() {
            Some(line) if rune::text::advance(&format!("{line} {word}"), type_::CAPTION) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}
