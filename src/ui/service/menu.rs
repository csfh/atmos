//! The menu of atmosd. What it says while atmosd is there comes from that.

use atmos_metrics::view::{Service, Switch};
use rune::tok::space;
use rune::{Align, El, col, el, text};

use super::{LOST, REOPEN, TRIGGER, until, why};
use crate::feed::Lost;
use crate::state::AppState;
use crate::theme::type_;
use crate::ui::kit::{self, Pressed, Ui};

const PAD: f32 = 4.0;

/// "Restart" alone could be the machine.
const RESTART: &str = "Restart the service";

pub(super) fn menu(u: &Ui) {
    let service = &u.s.feed.frame().service;
    let items = col()
        .key("items")
        .w_full()
        .gap(1.0)
        .children(service.record.as_ref().map(|record| recording(u, record, &service.hint)))
        .children(service.record.is_some().then(|| edge(u, "edge").my(3.0)))
        .child(again(u))
        .children((!service.log.label.is_empty()).then(|| log(u, service)));
    let menu = col()
        .key("service-menu")
        .role("menu")
        .label("Service")
        // Up, Down and letters move in it.
        .focus_group()
        .w(280.0)
        .padding(PAD)
        .child(head(u, service))
        .child(edge(u, "head-edge").mb(4.0))
        .child(items);
    kit::drop_menu(u, TRIGGER, Align::End, menu);
}

/// A line from side to side, over the padding of the menu.
fn edge(u: &Ui, key: &str) -> El {
    el().key(key).h(u.p.hair).mx(-PAD).fill(u.p.t.separator).a11y_hidden()
}

/// How it is, and what that means.
fn head(u: &Ui, service: &Service) -> El {
    let p = u.p;
    let (title, about) = match u.s.feed.lost() {
        _ if u.s.feed.restarting() => {
            ("The Atmos service is restarting", "It will be back in a moment.".to_string())
        }
        Some(lost) => (LOST, without(lost)),
        None => (service.title.as_str(), service.about.clone()),
    };
    col()
        .key("head")
        .w_full()
        .px(space::S2)
        .pt(space::S2)
        .pb(space::S3)
        .gap(2.0)
        .child(text(title).key("title").font(type_::STRONG).color(p.t.text))
        .child(kit::prose(p, &about).key("about").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere())
}

/// What is so for as long as it is gone.
fn without(lost: &Lost) -> String {
    let about = format!("{} Until {}, changes fail.", why(lost), until(lost));
    // Its log can't be asked for then.
    if *lost == Lost::Absent { about + " `atmos service logs` may say why." } else { about }
}

/// Whether history is recorded while Atmos is closed.
fn recording(u: &Ui, record: &Switch, hint: &str) -> El {
    let (s, p) = (u.s, u.p);
    let (on, turns) = s.feed.flipped(record);
    let trouble = s.feed.work(&turns.key).and_then(|work| work.trouble());
    let hint = kit::prose(p, trouble.unwrap_or(hint))
        .key("hint")
        .font(type_::HINT)
        .color(if trouble.is_some() { p.danger } else { p.t.text_secondary })
        .wrap_anywhere();
    let name = text(record.label.as_str()).key("name").font(type_::LABEL).color(p.t.text);
    let labels = col().key("labels").grow(1.0).min_w(0.0).gap(2.0).child(name).child(hint);
    let can = s.feed.lost().is_none();
    let item = kit::menu_item(p, "service-collect", &record.label, can)
        .role("menuitemcheckbox")
        .checked(on)
        .py(6.0)
        .justify_between()
        .gap(space::S3)
        .child(labels.a11y_hidden())
        // The highlight of the line says where the keyboard is.
        .child(kit::toggle_switch(p, "service-collect switch", on).no_focus_ring());
    let record = record.clone();
    if can { item.pressed(move |s: &mut AppState| s.flip(&record)) } else { item }
}

/// What has it start again. Without one, that is another window.
fn again(u: &Ui) -> El {
    let (feed, p) = (&u.s.feed, u.p);
    if feed.lost().is_some() && !feed.hangs() {
        return kit::menu_item(p, "service-reopen", REOPEN, true).child(name(u, REOPEN)).pressed_tx(AppState::reopen);
    }
    // Nothing is cut short.
    let can = is_there(u) && feed.busy().next().is_none();
    let item = kit::menu_item(p, "service-restart", RESTART, can).child(name(u, RESTART));
    if can { item.pressed(AppState::restart_service) } else { item }
}

fn log(u: &Ui, service: &Service) -> El {
    let (can, label) = (is_there(u), &service.log.label);
    let item = kit::menu_item(u.p, "service-log", label, can).child(name(u, label));
    if can { item.pressed(AppState::show_service_log) } else { item }
}

fn is_there(u: &Ui) -> bool {
    u.s.feed.lost().is_none() && !u.s.feed.restarting()
}

fn name(u: &Ui, words: &str) -> El {
    text(words).key("name").font(type_::LABEL).color(u.p.t.text).a11y_hidden()
}
