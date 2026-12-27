//! How the service behind the pages is doing, at the top of the window, and what can be done with it.

use rune::tok::space;
use rune::{Align, El, Transition, col, el, icon, text};

use crate::hub::Hub;
use crate::metrics::{ABSENT, Action, Call, HANGS, Metric, Work};
use crate::phrases::sentence;
use crate::state::{AppState, Toast};
use crate::theme::type_;
use crate::ui::icons;
use crate::ui::kit::{self, Pressed as _, Ui};

/// What the menu is called among those that can be open.
pub const MENU: &str = "service";
const TRIGGER: &str = "live";

/// One ring that spreads from the dot and is gone.
const SPREADS: &[rune::Beat] = &[rune::Beat::new(0.0).opacity(0.5), rune::Beat::new(0.8).opacity(0.0).scale(3.0)];

/// Whether what the pages show is current. It opens a menu.
pub fn status(u: &Ui) -> El {
    let (s, p) = (u.s, u.p);
    // Why it is gone is told over the page, once it is gone for longer than a restart takes.
    let (color, said) = match s.metrics.lost() {
        _ if s.metrics.restarting() => (p.warn_dot, "Restarting…"),
        Some(_) if s.alone() => (p.warn_dot, "Not connected"),
        Some(_) => (p.warn_dot, "Connecting…"),
        None if !s.metrics.heard() => (p.text_tertiary, "Connecting…"),
        None => (p.ok_dot, "Live"),
    };
    if s.shows_menu(MENU) {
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
    kit::menu_trigger(u, TRIGGER, MENU)
        .h(28.0)
        .px(space::S2)
        .gap(6.0)
        .center_y()
        .label(format!("Service: {said}"))
        .child(el().key("dot").size(6.0, 6.0).radius(3.0).fill(color).children(ring).a11y_hidden())
        .child(text(said).key("status").font(type_::LABEL).color(p.t.text_secondary).a11y_hidden())
        .child(icon(&icons::CHEVRON_DOWN, 14.0).key("chevron").color(p.t.text_secondary).a11y_hidden())
}

/// What is said when atmosd is gone. It may well be running.
pub const LOST: &str = "Not connected to the Atmos service";

/// For a window that is older than the service, or has none. It is started with a window.
pub const REOPEN: &str = "Reopen Atmos";

/// Why it is, as a sentence below [`LOST`], which has named the service.
pub fn why_lost(reason: &str) -> String {
    let said = match reason.strip_prefix("the Atmos service ") {
        Some(did) => sentence(&format!("it {did}")),
        None => sentence(reason),
    };
    if reason == HANGS { said + " If that lasts, it is restarted." } else { said }
}

/// What brings the connection back, after "Until".
pub fn until(s: &AppState) -> &'static str {
    if s.metrics.updated() { "you reopen it" } else { "the connection is back" }
}

fn menu(u: &Ui) {
    const PAD: f32 = 4.0;
    let (s, p) = (u.s, u.p);
    let lost = s.metrics.lost();
    let about = match lost {
        _ if s.metrics.restarting() => "It will be back in a moment.".into(),
        // Its log can't be asked for then.
        Some(ABSENT) => {
            format!("{} Until {}, changes fail. `atmos service logs` may say why.", why_lost(ABSENT), until(s))
        }
        Some(reason) => format!("{} Until {}, changes fail.", why_lost(reason), until(s)),
        None => "Reads this machine for these pages and makes your changes.".into(),
    };
    let title = match lost {
        _ if s.metrics.restarting() => "The Atmos service is restarting",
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
        Some(Work::Failed(reason, _)) => Some(sentence(reason)),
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
    let collect = kit::menu_item(p, "service-collect", "Record history in the background", can)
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
    const RESTART: &str = "Restart the service";
    const LOG: &str = "Show the service log";
    let words = |words: &'static str| text(words).key("name").font(type_::LABEL).color(p.t.text).a11y_hidden();
    let can = lost.is_none() && !s.metrics.restarting();
    let again = if lost.is_some() && !s.metrics.hangs() {
        kit::menu_item(p, "service-reopen", REOPEN, true).child(words(REOPEN)).pressed(AppState::reopen)
    } else {
        // Nothing is cut short.
        let can = can && s.metrics.busy().next().is_none();
        let row = kit::menu_item(p, "service-restart", RESTART, can).child(words(RESTART));
        if can { row.pressed(AppState::restart_service) } else { row }
    };
    let log = kit::menu_item(p, "service-log", LOG, can).child(words(LOG));
    let log = if can { log.pressed(AppState::show_service_log) } else { log };
    let items = col().key("items").w_full().gap(1.0).child(collect).child(edge("edge").my(3.0)).child(again).child(log);

    let menu = col()
        .key("service-menu")
        .role("menu")
        .label("Service")
        // Up, Down and letters move in it.
        .focus_group()
        .w(280.0)
        .padding(PAD)
        .child(head)
        .child(edge("head-edge").mb(4.0))
        .child(items);
    kit::drop_menu(u, TRIGGER, Align::End, menu);
}

impl AppState {
    /// Has the service start again, once it has saved its history.
    pub fn restart_service(&mut self) {
        self.overlay = None;
        self.metrics.restart();
    }

    /// Opens Atmos anew in place of this window and on its page: the version that was installed since, and with a
    /// service, which is started along with it.
    pub fn reopen(&mut self) {
        self.overlay = None;
        let why = self.reopens.map_or_else(|| "there is nothing to open".into(), |reopens| reopens(self.active_hub));
        let text = format!("Atmos couldn't be reopened: {why}. Close this window and open it again.");
        self.toasts.all.retain(|toast| toast.key != "reopen");
        self.toasts.all.push(Toast { key: "reopen".into(), hub: Hub::Services, text, failed: true, until: None });
    }

    /// Opens what the service said lately in a terminal.
    pub fn show_service_log(&mut self) {
        self.overlay = None;
        let call = Call::new(Action::AtmosShowLog);
        // Nothing here has a place to say that it failed.
        self.toasts.left.insert(call.key(), Hub::Services);
        self.run(&call);
    }
}
