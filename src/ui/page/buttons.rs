//! The buttons of rows, and what pressing them does.

use std::rc::Rc;

use rune::{El, Side, Tx};

use crate::metrics::{Call, Work};
use crate::pages::{self, Button, Does, Entry};
use crate::state::{AppState, Dialog, Step, Target};
use crate::ui::icons;
use crate::ui::kit::{self, CONTROL, Pressed, TIP_DELAY, Ui, Weight, button, safe, tipped};

/// A button that does something at once, or asks first.
pub(super) fn press(u: &Ui, key: &str, about: &str, b: &Button, weight: Weight) -> El {
    let busy = matches!(u.s.metrics.work(&b.key()), Some(Work::Busy));
    // Those of a page are mostly called by what they do: "Scan for networks" with "Scan" on its button. In a list
    // the name is that of a thing, and an app may be called Open Office.
    let ours = !matches!(weight, Weight::Quiet);
    let says_it = |about: &str| {
        about.strip_prefix(&*b.label).is_some_and(|rest| rest.is_empty() || ours && rest.starts_with(' '))
    };
    let spoken = if says_it(about) { about.to_string() } else { format!("{}: {about}", b.label) };
    let own = safe(key);
    let copied = u.s.copied.as_ref().is_some_and(|(of, _)| *of == own);
    let (b, about) = (b.clone(), about.to_string());
    let (label, spoken) = if copied { ("Copied".to_string(), "Copied".into()) } else { (b.label.clone(), spoken) };
    let can = can_press(u.s, &b);
    let needs = !matches!(b.does, Does::Copy(_) | Does::Ignore(_));
    if !can {
        let button = button(u.p, &own, &label, weight, false).label(spoken);
        return if u.s.alone() { u.served(&own, button) } else { button };
    }
    let button = button(u.p, &own, &label, weight, !busy).focusable(true).label(spoken);
    let button = if needs { u.served(&own, button) } else { button };
    let does = pressing(own, about, b);
    button.pressed_tx(move |s: &mut AppState, tx: &mut Tx| {
        // It keeps the focus, for when what it started is done.
        if !busy {
            does(s, tx);
        }
    })
}

/// Whether what a button does can be done now.
fn can_press(s: &AppState, b: &Button) -> bool {
    match &b.does {
        Does::Run(call) => !s.alone() && pages::action_waits_for(s, call.action).is_none(),
        Does::Set(..) | Does::Edit(_) => !s.alone(),
        Does::Copy(_) | Does::Ignore(_) => true,
    }
}

/// The key of the button that opens the menu of a row.
pub(super) fn more_key(row: &str) -> String {
    safe(&format!("{row} more"))
}

/// What the buttons of an entry do, for the menu of its row, in the order that they stand there, and then what only
/// the menu has. What copies has its own line there.
pub(super) fn acts(u: &Ui, key: &str, entry: &Entry) -> Vec<kit::Act> {
    let buttons =
        entry.buttons.iter().chain(&entry.asides).enumerate().filter(|(_, b)| !matches!(b.does, Does::Copy(_)));
    let act = |(i, b): (usize, &Button)| {
        let busy = matches!(u.s.metrics.work(&b.key()), Some(Work::Busy));
        // What has no button of its own is done with that of the menu.
        let own = if i < entry.buttons.len() { format!("{key} button {i}") } else { more_key(key) };
        let own = safe(&own);
        let does = pressing(own.clone(), entry.name(), b.clone());
        kit::Act { does: b.label.clone(), danger: b.danger, can: can_press(u.s, b) && !busy, own, run: Rc::new(does) }
    };
    let show = entry.leads.clone().map(|(home, sought)| {
        let own = safe(&format!("{key} show"));
        let does = shows(own.clone(), home, sought);
        kit::Act { does: SHOW.into(), can: true, danger: false, own, run: Rc::new(move |s, _| does(s)) }
    });
    let mut acts: Vec<_> = buttons.map(act).collect();
    let shown = entry.buttons.iter().filter(|b| !matches!(b.does, Does::Copy(_))).count();
    acts.splice(shown..shown, show);
    acts
}

/// What happens when the button `own` is pressed, which belongs to `about`.
fn pressing(own: String, about: String, b: Button) -> impl Fn(&mut AppState, &mut Tx) {
    move |s, tx| {
        s.note_focus(Some(&own));
        if let (Does::Run(call), Some(asks)) = (&b.does, b.asks) {
            return s.with_file(&about, asks, call.clone(), tx);
        }
        if let Does::Edit(metric) = b.does {
            return match pages::is_folder(metric) {
                true => s.choose_folder(metric, &about, tx),
                false => s.ask_text(metric, &about),
            };
        }
        if let Does::Copy(what) = b.does {
            tx.copy(what);
            s.copied = Some((own.clone(), None));
            return;
        }
        if b.confirm.is_none() && b.fields.is_empty() {
            return match &b.does {
                Does::Run(call) => s.run(call),
                Does::Set(metric, value) => s.set_here(*metric, value.clone()),
                Does::Ignore(problem) => s.ignore(problem),
                // These are done already.
                Does::Edit(_) | Does::Copy(_) => {}
            };
        }
        ask_first(s, &about, &b);
    }
}

/// Opens the dialog of a button, which belongs to `about`.
pub(super) fn ask_first(s: &mut AppState, about: &str, b: &Button) {
    s.ask(Dialog {
        title: match &b.title {
            Some(title) => title.clone(),
            None => {
                let words = [b.label.as_str(), b.of, about].into_iter().filter(|part| !part.is_empty());
                words.collect::<Vec<_>>().join(" ") + if b.confirm.is_some() { "?" } else { "" }
            }
        },
        body: b.confirm.clone().unwrap_or_else(|| b.tells.clone()),
        fields: b.fields.clone(),
        button: b.label.clone(),
        danger: b.danger,
        target: match &b.does {
            Does::Run(call) => Target::Run(call.clone()),
            Does::Set(metric, _) => Target::Set(*metric),
            // These never ask here.
            Does::Edit(_) | Does::Ignore(_) | Does::Copy(_) => return,
        },
        step: Step::Asking,
    });
}

/// The button that mutes what a slider in the row `key` is for.
pub(super) fn mute_button(u: &Ui, key: &str, name: &str, on: bool, flip: Call) -> El {
    const MUTE: &str = "Mute";
    let own = format!("{key} mute");
    let glyph = if on { &icons::MUTED } else { &icons::SOUND };
    let (focus, of) = (own.clone(), name.to_string());
    let button = kit::icon_button(u.p, &own, glyph, &format!("{MUTE}: {name}"), CONTROL).role("switch").checked(on);
    let button = button.pressed(move |s: &mut AppState| {
        s.note_focus(Some(&focus));
        s.flip(&flip, MUTE, &of);
    });
    tipped(u, button, &own, if on { "Unmute" } else { MUTE }, (Side::Top, TIP_DELAY))
}

/// The button that leads to the page of what a row is about.
pub(super) const SHOW: &str = "Show";

/// What that button does, `own` being its key: it goes there, and searches the list there for `sought`.
pub(super) fn shows(own: String, home: pages::Found, sought: String) -> impl Fn(&mut AppState) {
    move |s| {
        s.lead(&home, &own);
        if let Some(list) = home.key.as_ref().filter(|_| !sought.is_empty()) {
            *s.field(list) = rune::TextEdit::new(&sought);
        }
    }
}
