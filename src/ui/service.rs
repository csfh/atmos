//! How the service behind the pages is doing, at the top of the window, and what can be done with it.

use rune::tok::space;
use rune::{Align, Color, El, KeyEvent, Side, Transition, Tx, Vec2, col, el, icon, row, text};

use crate::hub::Hub;
use crate::metrics::{Metric, Work};
use crate::state::{AppState, Overlay, Toast};
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{self, Pressed as _, Ringed as _, Ui, sentence};

/// What the menu is called among those that can be open.
pub const MENU: &str = "service";
const TRIGGER: &str = "live";

/// One ring that spreads from the dot and is gone.
const SPREADS: &[rune::Beat] = &[rune::Beat::new(0.0).opacity(0.5), rune::Beat::new(1.1).opacity(0.0).scale(3.0)];

/// Whether what the pages show is current. It opens a menu.
pub fn status(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    // Why it is gone is told over the page, once it is gone for longer than a restart takes.
    let (color, said) = match s.metrics.lost() {
        Some(_) if s.metrics.restarting() => (p.warn_dot, "Restarting…"),
        Some(_) if s.alone() => (p.warn_dot, "Not connected"),
        Some(_) => (p.warn_dot, "Connecting…"),
        None if !s.metrics.heard() => (p.text_tertiary, "Connecting…"),
        None => (p.ok_dot, "Live"),
    };
    let open = matches!(&s.overlay, Some(Overlay::Menu(of)) if of == MENU);
    if open {
        menu(u);
    }
    let ring = (said == "Live" && s.beats > 0).then(|| {
        el().key(format!("ring-{}", s.beats))
            .size(6.0, 6.0)
            .absolute(0.0, 0.0)
            .radius(3.0)
            .fill(color)
            .transition(Transition::none())
            .sequence(rune::Sequence::new(SPREADS))
    });
    row()
        .key(TRIGGER)
        .h(28.0)
        .px(space::S2)
        .gap(6.0)
        .center_y()
        .radius(p.corner(radius::CONTROL))
        .role("button")
        .label(format!("Service: {said}"))
        .expanded(open)
        .focusable(true)
        .ringed(p, TRIGGER)
        .hover(p.t.hover)
        .press(p.t.press)
        .on_press(open_menu)
        .on_key(|s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            let opens = kit::opens_menu(ev);
            if opens && !tx.key_repeat() {
                open_menu(s);
            }
            opens
        })
        .child(el().key("dot").size(6.0, 6.0).radius(3.0).fill(color).children(ring).a11y_hidden())
        .child(text(said).key("status").font(type_::LABEL).color(p.t.text_secondary).a11y_hidden())
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

/// What is said when atmosd is gone. It may well be running.
pub const LOST: &str = "Not connected to the Atmos service";

/// For a window that is older than the service.
pub const REOPEN: &str = "Reopen Atmos";

/// Why it is, as a sentence below [`LOST`], which has named the service.
pub fn why_lost(reason: &str) -> String {
    match reason.strip_prefix("the Atmos service ") {
        Some(did) => sentence(&format!("it {did}")),
        None => sentence(reason),
    }
}

/// What brings the connection back, after "Until".
pub fn until(s: &AppState) -> &'static str {
    if s.metrics.updated() { "you reopen it" } else { "the connection is back" }
}

fn open_menu(s: &mut AppState) {
    s.overlay = Some(Overlay::Menu(MENU.into()));
}

fn menu(u: &Ui) {
    const PAD: f32 = 4.0;
    let (s, p) = (u.s, u.p);
    let lost = s.metrics.lost();
    let about = match lost {
        Some(_) if s.metrics.restarting() => "It will be back in a moment.".into(),
        Some(reason) => format!("{} Until {}, changes fail.", why_lost(reason), until(s)),
        None => "Reads this machine for these pages and makes your changes.".into(),
    };
    let title = match lost {
        Some(_) if s.metrics.restarting() => "The Atmos service is restarting",
        Some(_) => LOST,
        None => "The Atmos service is running",
    };
    let head = col()
        .key("head")
        .w_full()
        .px(space::S2)
        .pt(space::S2)
        .pb(space::S3)
        .gap(2.0)
        .child(text(title).key("title").font(type_::STRONG).color(p.t.text))
        .child(kit::prose(p, &about).key("about").font(type_::HINT).color(p.t.text_secondary).wrap_anywhere());
    // From side to side, over the padding of the menu.
    let edge = |key: &str| el().key(key).h(p.hair).mx(-PAD).fill(p.t.separator).a11y_hidden();

    let on = s.metrics.flag(Metric::HistoryCollecting);
    let failed = match s.metrics.work(Metric::HistoryCollecting.name()) {
        Some(Work::Failed(reason)) => Some(sentence(reason)),
        _ => None,
    };
    let hint = kit::prose(p, failed.as_deref().unwrap_or("Also while Atmos is closed."))
        .key("hint")
        .font(type_::HINT)
        .color(if failed.is_some() { p.danger } else { p.t.text_secondary })
        .wrap_anywhere();
    let labels = col().key("labels").grow(1.0).min_w(0.0).gap(2.0);
    let labels = labels.child(text("Record history in the background").key("name").font(type_::LABEL).color(p.t.text));
    let can = lost.is_none() && on.is_some();
    let collect = item(u, "service-collect", "Record history in the background", can)
        .role("menuitemcheckbox")
        .checked(on == Some(true))
        .py(6.0)
        .justify_between()
        .gap(space::S3)
        .child(labels.child(hint).a11y_hidden())
        // The highlight of the line says where the keyboard is.
        .child(kit::toggle_switch(p, "service-collect switch", on == Some(true)).no_focus_ring());
    let collect = if can {
        collect.pressed(move |s: &mut AppState| {
            s.metrics.set(Metric::HistoryCollecting, crate::metrics::Value::Flag(on != Some(true)));
        })
    } else {
        collect
    };

    // "Restart" alone could be the machine.
    const START: &str = "Start the service";
    const RESTART: &str = "Restart the service";
    const LOG: &str = "Show the service log";
    let words = |words: &'static str| text(words).key("name").font(type_::LABEL).color(p.t.text).a11y_hidden();
    let hangs = s.metrics.hangs();
    let again = if s.metrics.updated() {
        item(u, "service-reopen", REOPEN, true).child(words(REOPEN)).pressed(AppState::reopen)
    } else if lost.is_some() && !hangs && !s.metrics.restarting() {
        let can = !s.metrics.retrying();
        let row = item(u, "service-start", START, can).child(words(START));
        if can { row.pressed(AppState::start_service) } else { row }
    } else {
        // Nothing is cut short.
        let can = if hangs { !s.metrics.restarting() } else { lost.is_none() && s.metrics.busy().next().is_none() };
        let row = item(u, "service-restart", RESTART, can).child(words(RESTART));
        if can { row.pressed(AppState::restart_service) } else { row }
    };
    let log = item(u, "service-log", LOG, true).child(words(LOG)).pressed(AppState::show_service_log);
    let items = col().key("items").w_full().gap(1.0).child(collect).child(edge("edge").my(3.0)).child(again).child(log);

    let menu = col()
        .key("service-menu")
        .role("menu")
        .label("Service")
        // Up, Down and letters move in it.
        .focus_group()
        .w(280.0)
        .padding(PAD)
        .fill(p.menu)
        .focus_return(TRIGGER)
        .modal(true, |s: &mut AppState| s.overlay = None)
        .child(head)
        .child(edge("head-edge").mb(4.0))
        .child(items);
    let menu = kit::pops(kit::floating(p, menu), Vec2::new(1.0, 0.0), -space::S2);
    let mut layer = u.layer.borrow_mut();
    layer.push(kit::scrim("service-scrim", Color::TRANSPARENT));
    layer.push(menu.anchored_fit(TRIGGER, Side::Bottom, Align::End, 4.0));
}

/// One line of the menu.
fn item(u: &Ui, key: &str, label: &str, can: bool) -> El {
    let p = u.p;
    let item = row()
        .key(key)
        .role("menuitem")
        .label(label)
        .min_h(kit::CONTROL)
        .w_full()
        .px(space::S2)
        .center_y()
        .radius(p.corner(5.0))
        .focusable(true)
        .disabled(!can);
    if can { item.focus_highlight(p.selected).press(p.t.press) } else { item.opacity(0.5) }
}

impl AppState {
    /// Looks for the service at once, which starts it. The bar over the page says how that goes.
    pub fn start_service(&mut self) {
        self.overlay = None;
        self.metrics.retry();
    }

    /// Has the service end, once it has saved its history. The window starts it again.
    pub fn restart_service(&mut self) {
        self.overlay = None;
        if let Err(text) = self.metrics.restart() {
            self.service_failed("service restart", text);
        }
    }

    /// Starts the version that was installed since, in place of this window and on its page.
    pub fn reopen(&mut self) {
        self.overlay = None;
        let why = crate::single::reopen(self.active_hub);
        self.service_failed(
            "reopen",
            format!("Atmos couldn't be reopened: {why}. Close this window and open it again."),
        );
    }

    /// Opens what the service said lately in a terminal.
    pub fn show_service_log(&mut self) {
        self.overlay = None;
        if let Err(text) = self.metrics.show_log() {
            self.service_failed("service log", text);
        }
    }

    /// Nothing here has a place to say so.
    fn service_failed(&mut self, key: &str, text: String) {
        self.toasts.retain(|toast| toast.key != key);
        self.toasts.push(Toast { key: key.into(), hub: Hub::Services, text, failed: true, until: None });
    }
}
