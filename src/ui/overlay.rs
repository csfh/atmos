//! What lies over the page: dialogs, and the bar that asks whether to keep a change.

use rune::tok::space;
use rune::{
    Color, El, Key, KeyEvent, ScrollSpec, Spring, SpringPair, TextEdit, Transition, Tx, Vec2, col, el, icon, row, text,
};

use crate::arrange;
use crate::hub::Hub;
use crate::metrics::{Action, AtmosTrialsRow, DisplaysConnectedRow, Metric, Value, Work};
use crate::pages;
use crate::scale::Scale;
use crate::state::{AppState, Dialog, Field, STARRED, Step, Toast, page_key};
use crate::theme::{Paint, radius, type_};
use crate::ui::kit::{
    Editing, Pressed, ROW_PAD, Ui, Weight, bare, boxed, button, edged, field, floating, grown, icon_button, long_field,
    mid_sentence, missing, pops, prose, safe, scrim, sentence, slider_steps, told_whole, with_scroll_bar, working,
};
use crate::ui::{LANDING, LEAST, RAIL, icons, service};

/// The key of the button that closes a dialog and does nothing. One without fields opens with the focus on it.
pub const CANCEL: &str = "dialog-cancel";

pub fn dialog(u: &Ui, dialog: &Dialog) {
    /// The least space between a dialog and the edge of the window, and that around its body.
    const EDGE: f32 = 16.0;
    const AROUND: f32 = 4.0;
    let (s, p) = (u.s, u.p);
    /// The space around all that the dialog holds.
    const PAD: f32 = 20.0;
    // In a low window the body scrolls, so that the buttons are always there. The space around it is
    // part of it, for the rings around its fields, and at the right for its scroll bar.
    let mut held = col().key("held").w_full().padding(AROUND).pr(PAD).gap(16.0);
    let title = text(dialog.title.clone()).key("title").role("heading").level(2).font(type_::HEADING);
    let says = prose(p, &dialog.body).key("text").font(type_::BODY).color(p.t.text_secondary).wrap_anywhere();
    held = held.child(
        col()
            .key("about")
            .w_full()
            .gap(6.0)
            .child(title.color(p.t.text).wrap_anywhere())
            .children((!dialog.body.is_empty()).then_some(says)),
    );
    let (replaces, taken_keys) = (&s.replaces, s.taken_keys(dialog));
    for f in &dialog.fields {
        let key = f.key();
        let label = match f.label {
            // The value itself, and not what is done with it.
            "" => dialog.title.strip_prefix("Change ").map_or_else(|| dialog.title.clone(), super::kit::capital),
            label if f.optional => format!("{label} (optional)"),
            label => label.to_string(),
        };
        let lacks = dialog.step == Step::Missing && s.lacks(f);
        let focused = s.fields.get(&key).is_some_and(|edit| edit.focused);
        let sent = matches!(dialog.step, Step::Sent(_));
        let (own, long) = (key.clone(), f.long);
        let changed = move |s: &mut AppState, _: &mut Tx| {
            if long {
                s.one_line(&own);
            }
            s.reconsider();
        };
        let editing = Editing::of(&key, changed).fixed(sent);
        // Said to be one: an address in gray could be taken for what is there already.
        let example = if f.example.is_empty() { String::new() } else { format!("For example, {}", f.example) };
        let input = match f.long {
            true => long_field(p, s, &key, &label).placeholder(example, p.t.text_secondary),
            false => field(p, s, &key, &label, &example),
        };
        let input = input.on_submit(|s: &mut AppState, _: &mut Tx| s.accept());
        let mut input = editing.input(s, input, |s: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            slider_steps(ev).is_some_and(|steps| s.step_value(steps)) || tabbed(s, ev, tx)
        });
        if sent {
            input = input.read_only(true).caret(Color::TRANSPARENT, p.accent.alpha(0.3));
        }
        let wants = missing(match f.label {
            // Of what is typed for a slider the title says what it is of, and that isn't what is typed.
            "" if dialog.title.starts_with("Change ") && dialog.target.lever().is_none() => &label,
            "" => "Value",
            label => label,
        });
        // What is wrong stands at the field that it is about.
        let refused = match &dialog.step {
            Step::Refused(reason, Some(about)) if *about == f.name => Some(reason),
            _ => None,
        };
        if lacks || refused.is_some() {
            input = input.invalid(true).description(refused.cloned().unwrap_or(wants.clone()));
        }
        let filled = if f.long { grown(u, &key, input) } else { boxed(p, s, &key, input) };
        let filled = filled.gap(space::S1).children(f.secret.then(|| reveal(p, s, f)));
        let filled = editing.menu(u, s.fields.get(&key), filled);
        // Its field is a target as large as both.
        let to = key.clone();
        let written = text(label).key("label").font(type_::LABEL).color(p.t.text_secondary).a11y_hidden();
        let written = written.on_press(move |s: &mut AppState| s.enter_field(&to));
        held = held.child(
            col()
                .key(format!("{key}-field"))
                .w_full()
                .gap(space::S1)
                .children((!f.label.is_empty()).then_some(written))
                .child(if lacks || refused.is_some() { wrong(p, filled, focused) } else { filled })
                .children(lacks.then(|| problem(p, &wants)))
                .children(refused.map(|reason| problem(p, reason).live_region(rune::LiveRegion::Assertive)))
                .children(replaces.as_ref().filter(|_| f.name == "name").map(|what| taken(p, what)))
                .children(taken_keys.as_ref().filter(|_| f.name == "keys").map(|what| taken(p, what))),
        );
    }
    if let Step::Refused(reason, None) = &dialog.step {
        held = held.child(problem(p, reason).live_region(rune::LiveRegion::Assertive));
    }
    let weight = if dialog.danger { Weight::Danger } else { Weight::Strong };
    let busy = matches!(dialog.step, Step::Sent(_));
    let accept = if replaces.is_some() { "Replace" } else { &dialog.button };
    let waits = working(p, "Working…", type_::HINT);
    // At the other side, as it takes nothing of what was typed.
    let reset = dialog.target.lever().and_then(|lever| {
        let usual = Scale::of(lever.metric).usual.filter(|usual| s.level(&lever) != Some(*usual))?;
        let does = format!("Reset to default ({})", pages::write(lever.metric, &Value::Number(usual)));
        let reset = button(p, "dialog-reset", "Reset to default", Weight::Quiet, !busy).label(does);
        // Its words begin where those above it do.
        Some(reset.ml(-space::S2).pressed(AppState::accept_usual))
    });
    let buttons = row()
        .key("buttons")
        .w_full()
        .pl(AROUND)
        .pr(PAD)
        .pb(AROUND)
        .gap(space::S2)
        .justify_end()
        .center_y()
        .children(reset)
        .child(el().key("between").grow(1.0))
        .children(busy.then_some(waits))
        .child(button(p, CANCEL, "Cancel", Weight::Plain, true).pressed(AppState::dismiss))
        .child(button(p, "dialog-accept", accept, weight, !busy).pressed(AppState::accept));
    let body = col()
        .w_full()
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_edge_fade(12.0)
        .scroll_margin(space::S3)
        .child(held);
    let panel = col()
        .key("dialog")
        // One that only asks whether to go on interrupts, and is announced as such.
        .role(if dialog.fields.is_empty() { "alertdialog" } else { "dialog" })
        .label(dialog.title.clone())
        // What it is about to do is read as it opens, not only by who looks for it.
        .description(bare(&dialog.body))
        .w_full()
        .max_w(400.0)
        .max_h(u.cx.layout_with("atmos-window", |[_, _, _, h]| h - 2.0 * EDGE).unwrap_or(f32::MAX))
        .padding(PAD - AROUND)
        .pr(0.0)
        .gap(space::S6 - AROUND)
        .fill(p.t.card)
        .modal(!s.wants_answer(dialog), AppState::dismiss)
        // The window doesn't hear the keys that are pressed in here, and this none of its fields.
        .on_key(tabbed)
        .child(with_scroll_bar(u, "body-area", "body", "held", body).shrink())
        .child(buttons);
    let mut layer = u.layer.borrow_mut();
    layer.push(scrim("dialog-scrim", Color::BLACK.alpha(if p.dark { 0.5 } else { 0.3 })));
    // Rune gives the keyboard back to what had it, which is gone if that was the menu that led here.
    let panel = match dialog.target.lever().map(|lever| lever.key()).or_else(|| s.asked_by.clone()) {
        Some(from) => panel.focus_return(from),
        None => panel,
    };
    // The panel is in the middle of it, so both grow from the same point.
    let place =
        el().key("dialog-layer").absolute(0.0, 0.0).w_full().h_full().padding(EDGE).center().child(floating(p, panel));
    layer.push(pops(place, Vec2::new(0.5, 0.5), 0.0));
}

/// Tab in a dialog is about to come to a field, whose text is then typed over.
fn tabbed(s: &mut AppState, ev: &KeyEvent, _: &mut Tx) -> bool {
    if ev.key == Key::Tab {
        s.select_fields();
        // From here on Rune shows where the focus is.
        s.ringed = None;
    }
    false
}

/// The button in a field for a password that shows what was typed, or hides it again. Whoever types
/// there goes on typing.
fn reveal(p: Paint, s: &AppState, field: &Field) -> El {
    let key = field.key();
    let shown = s.fields.get(&key).is_some_and(TextEdit::is_revealed);
    let (does, glyph) = if shown { ("Hide", &icons::EYE_OFF) } else { ("Show", &icons::EYE) };
    let label = format!("{does} {}", mid_sentence(field.label));
    icon_button(p, &format!("{key}-reveal"), glyph, &label, 20.0)
        .mr(-space::S1)
        .keeps_text_selection()
        .pressed(move |s: &mut AppState| s.field(&key).set_revealed(!shown))
}

/// Says that the name typed is taken, and what would be lost.
fn taken(p: Paint, what: &str) -> El {
    text(what)
        .key("taken")
        .font(type_::HINT)
        .color(p.t.text_secondary)
        .wrap_anywhere()
        .max_lines(3)
        .live_region(rune::LiveRegion::Polite)
}

/// What is wrong with what was typed.
fn problem(p: Paint, what: &str) -> El {
    prose(p, &sentence(what)).key("problem").font(type_::HINT).color(p.danger).wrap_anywhere()
}

/// The box of a field with something wrong. Only the one that is typed in has the ring, as elsewhere,
/// or several of them would all look typed in.
fn wrong(p: Paint, field: El, focused: bool) -> El {
    edged(p, field, p.danger, p.danger_fill, focused)
}

/// How things went that were left under way, in the corner of the page.
/// They are where they can be seen, also in a window with `hidden` of its width out of sight.
pub fn toasts(u: &Ui, hidden: f32) -> Option<El> {
    /// The height of a toast but for its lines, that of a line, and the most lines.
    const BARE: f32 = 43.0;
    const LINE: f32 = 16.0;
    const LINES: f32 = 3.0;
    let toasts = &u.s.toasts;
    // They stay on the page: where that is low, their texts are cut off sooner.
    let [w, h] = u.cx.layout_size("page-area").unwrap_or([f32::MAX; 2]);
    let wide = (w - hidden - 2.0 * space::S6).min(340.0);
    let (room, count) = (h - space::S6 - space::S2, toasts.len() as f32);
    let lines = ((room - (count - 1.0) * space::S2) / count - BARE) / LINE;
    (!toasts.is_empty()).then(|| {
        let shown = toasts.iter().map(|t| toast(u, t, wide, lines.clamp(1.0, LINES) as usize));
        let toasts = col()
            .key("toasts")
            .role("region")
            .label("Notifications")
            .pin(None, None, Some(space::S6 + hidden), Some(space::S6))
            .gap(space::S2)
            .on_hover_change(|s: &mut AppState, inside, _| s.toasts_held = inside)
            .children(shown);
        let toasts = if hidden > 0.0 { toasts.sticky_left(RAIL + w - hidden - space::S6 - wide) } else { toasts };
        // Not even a line each: the latest are in view.
        if lines < 1.0 {
            return toasts.max_h(room.max(BARE + LINE)).scroll(ScrollSpec { stick_bottom: true });
        }
        toasts
    })
}

fn toast(u: &Ui, toast: &Toast, width: f32, lines: usize) -> El {
    const CLOSE: f32 = 24.0;
    let p = u.p;
    // What takes a settings file back has no row of its own. It is told as using it is.
    let back = toast.key.starts_with(Action::ProfilesRestore.name());
    let of = if back { Action::OmafileUse.name() } else { &toast.key };
    let about = pages::place_of(toast.hub, of).map_or(toast.hub.label(), |(name, _)| name);
    let (glyph, color) = if toast.failed { (&icons::ALERT, p.danger) } else { (&icons::CHECK, p.ok) };
    let (key, shown) = (toast.key.clone(), toast.clone());
    // Which page it was is known. That it was the wrong one may not have been.
    let undo = toast.key == STARRED;
    let does = if undo { "Undo" } else { "Show" };
    let here = toast.hub == u.s.active_hub && !undo;
    let key_of = |toast: &Toast| format!("toast {}", safe(&toast.key));
    let toast_key = key_of(toast);
    // Closed, it leaves the focus to the next one or the page. "Show" leaves it to what it opens.
    let all = &u.s.toasts;
    let at = all.iter().position(|other| other.key == toast.key).unwrap_or(0);
    let next = all.get(at + 1).or_else(|| all[..at].last());
    let after = next.map_or_else(|| page_key(u.s.active_hub), key_of);
    let said = if toast.failed { sentence(&toast.text) } else { toast.text.clone() };
    let words = prose(p, &said).font(type_::HINT).color(p.t.text_secondary).wrap().max_lines(lines);
    let said = bare(&said);
    let words = told_whole(u, words, &format!("{toast_key} text"), &said, type_::HINT);
    // The buttons are on the line of the title. What it says has all of the width below them.
    let show = if here { 0.0 } else { rune::text::advance(does, type_::LABEL).ceil() + 2.0 * space::S2 + space::S1 };
    let taken = show + CLOSE + space::S2;
    let labels = col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        // Everything inside an announcement is announced too, each part by itself. So it is told
        // here in one piece, and the buttons stay outside.
        .role(if toast.failed { "alert" } else { "status" })
        .label(format!("{about}: {said}"))
        .child(text(about).key("about").font(type_::STRONG).color(p.t.text).truncate().mr(taken).a11y_hidden())
        .child(words.a11y_hidden());
    let close = icon_button(p, "toast-close", &icons::CLOSE, &format!("Close: {about}"), CLOSE)
        .focus_return(after.clone())
        .pressed(move |s: &mut AppState| s.toasts.retain(|toast| toast.key != key));
    let show = (!here).then(|| {
        let button = button(p, if undo { "toast-undo" } else { "toast-show" }, does, Weight::Quiet, true);
        let button = button.label(format!("{does}: {about}")).h(CLOSE);
        match undo {
            true => button.focus_return(after).pressed(move |s: &mut AppState| s.unstar_from_afar(shown.hub)),
            false => button.pressed(move |s: &mut AppState| s.follow(&shown)),
        }
    });
    // Level with the title, which is not as high as they are.
    let buttons = row().key("buttons").pin(None, Some(space::S2), Some(space::S2), None).gap(space::S1);
    let buttons = buttons.children(show).child(close);
    // Up from the edge it sits at, and out the same way.
    let springs = SpringPair::new(Spring::new(0.24, 0.0), Spring::new(0.16, 0.0));
    let rise = Transition::offset(0.0, space::S6).combined(Transition::opacity()).springs(springs);
    let card = row()
        .key(toast_key)
        .w(width)
        .padding(space::S3)
        .gap(space::S3)
        .items_start()
        .fill(p.menu)
        .transition(rise)
        .instant_changes()
        .focus_return(LANDING)
        .child(icon(glyph, 16.0).key("glyph").color(color).a11y_hidden())
        .child(labels)
        .child(buttons);
    floating(p, card)
}

/// Changes on trial, each with the time it has left. They are taken back when it runs out.
///
/// Like [`gone`], they show only where the page has made room.
pub fn trials(u: &Ui, now_ms: f64, hidden: f32) -> El {
    let trials = u.s.metrics.table::<AtmosTrialsRow>();
    // The keys answer the one that ends first.
    let after: Vec<_> = (0..trials.len()).map(|i| after_trial(u.s, &trials, i)).collect();
    let bars = trials.into_iter().zip(after).enumerate();
    let bars = bars.map(|(i, (trial, after))| ask_to_keep(u, trial, now_ms, i == 0).focus_return(after));
    let room = col().key("trials-room").clip_rounded(0.0).children(bars);
    // Nobody may miss what is undone unless they answer.
    if hidden > 0.0 { room.w(LEAST.0 - RAIL - u.p.hair - hidden).sticky_left(0.0) } else { room.w_full() }
}

/// Which menu of a display made this change.
fn menu_of(trial: &AtmosTrialsRow) -> Option<&'static str> {
    Some(match trial.name.split(' ').next()? {
        of if of == Action::DisplaysSetMode.name() => match trial.change.as_deref() {
            Some(change) if pages::is_of_rate(change) => "Refresh rate",
            _ => "Resolution",
        },
        of if of == Action::DisplaysSetScale.name() => "Scale",
        of if of == Action::DisplaysSetRotation.name() => "Rotation",
        _ => return None,
    })
}

/// What gets the focus when a bar goes that has it: the next bar, or else what made the change, if
/// that is on this page.
fn after_trial(s: &AppState, trials: &[AtmosTrialsRow], i: usize) -> String {
    let name = trials[i].name.as_str();
    if let Some(next) = trials.get(i + 1).or_else(|| trials[..i].last()) {
        return safe(&format!("trial-{}", next.name));
    }
    let of = name.split_once(' ').and_then(|(_, display)| {
        let pick = menu_of(&trials[i])?;
        let here = s.active_hub == Hub::Displays
            && s.metrics.table::<DisplaysConnectedRow>().iter().any(|d| d.on && d.name == display);
        here.then(|| safe(&format!("list {} {display} {pick}-trigger", Metric::DisplaysConnected.name())))
    });
    let layout = Metric::InputLayout.name();
    let of = of.or_else(|| match name {
        _ if s.active_hub != Hub::Input => None,
        _ if name == layout => Some(format!("{layout}-trigger")),
        _ => (name == Metric::InputLeftHanded.name()).then(|| name.into()),
    });
    of.unwrap_or_else(|| page_key(s.active_hub))
}

fn ask_to_keep(u: &Ui, trial: AtmosTrialsRow, now_ms: f64, first: bool) -> El {
    let p = u.p;
    let left = ((trial.until - now_ms) / 1000.0).ceil().clamp(0.0, 60.0);
    let (what, about) = match trial.name.as_str() {
        name if name == Metric::InputLayout.name() => ("Keep the new keyboard layout?", "Keyboard layout"),
        name if name == Metric::InputLeftHanded.name() => ("Keep the mouse buttons like this?", "Mouse buttons"),
        name if name == Action::DisplaysArrange.name() => ("Keep the new arrangement?", "Displays"),
        _ => match menu_of(&trial) {
            Some("Refresh rate") => ("Keep the new refresh rate?", "Refresh rate"),
            Some("Scale") => ("Keep the new scale?", "Scale"),
            Some("Rotation") => ("Keep the new rotation?", "Rotation"),
            _ => ("Keep the new resolution?", "Resolution"),
        },
    };
    let work = u.s.metrics.work(&format!("trial {}", trial.name));
    // The bar is there until atmosd says that the change is settled.
    let open = !matches!(work, Some(Work::Busy | Work::Done(_) | Work::Partly(_)));
    // Which of several displays it is, and how it was.
    let change = match trial.name.as_str() {
        name if name == Action::DisplaysArrange.name() => {
            let all = u.s.metrics.table::<DisplaysConnectedRow>();
            trial.change.as_deref().and_then(|change| arrange::told_change(change, &all))
        }
        name => trial.change.as_deref().map(|change| pages::told_of_display(name, change)),
    };
    let change = change.as_deref().filter(|change| !change.is_empty());
    // Told in one piece, and without the seconds, or it would be told again with each of them.
    let said = change.map_or(String::new(), |change| format!(" {}.", change.replace(" → ", " to ")));
    let mut told = format!("{what}{said} It is undone automatically unless you keep it.");
    if let Some(Work::Failed(reason)) = work {
        told = format!("{}. {told}", bare(&sentence(reason)).trim_end_matches('.'));
    }
    let failed = match work {
        Some(Work::Failed(reason)) => {
            // The bar takes its room from the page.
            let (key, reason) = (format!("trial {} failed", trial.name), sentence(reason));
            let words = prose(p, &reason).font(type_::HINT).color(p.danger).wrap().max_lines(2);
            Some(told_whole(u, words, &safe(&key), &bare(&reason), type_::HINT))
        }
        _ => None,
    };
    let (keep, undo) = (trial.name.clone(), trial.name.clone());
    let choice = |key: &str, label: &str, weight: Weight, name: String, keep: bool| {
        // All have room for the keys: with them "Keep" would come to where "Undo" just was.
        let (keys, ink, room) =
            if keep { ("Ctrl Enter", p.on_accent, 120.0) } else { ("Ctrl Z", p.text_raised, 128.0) };
        let shown = first && !u.narrow();
        let cap = shown.then(|| {
            text(keys).key("keys").transition(Transition::none()).font(type_::CAPTION).color(ink).a11y_hidden()
        });
        let button = button(p, key, label, weight, open).gap(space::S2).children(cap);
        let button = if u.narrow() { button } else { button.w(room) };
        if first { button.shortcut_hint(keys.replace(' ', "+")) } else { button }
            .label(format!("{label}: {}", change.unwrap_or(about).replace(" → ", " to ")))
            // It keeps the focus while it waits.
            .focusable(true)
            .pressed(move |s: &mut AppState| {
                if open {
                    s.metrics.settle_trial(&name, keep);
                }
            })
    };
    // They come with the bar.
    let line = |words: String, key| text(words).key(key).transition(Transition::none()).a11y_hidden();
    let card = row()
        .key(safe(&format!("trial-{}", trial.name)))
        .w_full()
        .max_w(crate::ui::page::PAGE)
        .px(ROW_PAD)
        .py(space::S3)
        .gap(space::S3)
        .center_y()
        .radius(p.corner(radius::CARD))
        .fill(p.accent.alpha(0.14))
        .border(p.hair, p.edge(p.accent))
        .child(
            col()
                .key("labels")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .role("alert")
                .label(told)
                .child(line(what.into(), "what").font(type_::STRONG).color(p.t.text))
                .children(
                    change.map(|change| {
                        line(change.into(), "change").font(type_::HINT).color(p.t.text).wrap().max_lines(3)
                    }),
                )
                .child(
                    line(format!("It is undone in {left:.0} second{}.", if left == 1.0 { "" } else { "s" }), "left")
                        .font(type_::HINT)
                        .color(p.t.text_secondary),
                )
                .children(failed.map(El::a11y_hidden)),
        )
        .child(choice("trial-undo", "Undo", Weight::Plain, undo, false))
        .child(choice("trial-keep", "Keep", Weight::Strong, keep, true));
    // As wide as the page, like [`gone`].
    col()
        .key(safe(&format!("row-{}", trial.name)))
        .transition(Transition::none())
        .w_full()
        .px(space::S6)
        .pb(space::S3)
        .items_center()
        .child(card)
}

/// Says that atmosd is gone, over every page: nothing on them can be relied on or changed.
///
/// The page below makes room for it, and it shows only where the page has: by itself it would come
/// and go right through the page's title.
pub fn gone(u: &Ui) -> El {
    col().key("gone-room").w_full().clip_rounded(0.0).children(alert(u))
}

fn alert(u: &Ui) -> Option<El> {
    let (s, p) = (u.s, u.p);
    let reason = s.metrics.lost().filter(|_| s.alone())?;
    let about =
        format!("{} Until {}, values may be outdated and changes fail.", service::why_lost(reason), service::until(s));
    let words = prose(p, &about).font(type_::HINT).color(p.t.text_secondary).wrap_anywhere().max_lines(3);
    let words = told_whole(u, words, "gone about", &bare(&about), type_::HINT);
    let (does, can) = if s.metrics.updated() {
        (service::REOPEN, true)
    } else if s.metrics.restarting() {
        ("Restarting…", false)
    } else if s.metrics.retrying() {
        ("Trying…", false)
    } else if s.metrics.hangs() {
        ("Restart service", true)
    } else {
        ("Try again", true)
    };
    let again = button(p, "try-again", does, Weight::Plain, can)
        // It keeps the focus while it waits.
        .focusable(true)
        .pressed(|s: &mut AppState| {
            if s.metrics.updated() {
                return s.reopen();
            }
            if s.metrics.restarting() || s.metrics.retrying() {
                return;
            }
            if s.metrics.hangs() { s.restart_service() } else { s.start_service() }
        });
    let labels = col()
        .key("labels")
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        // Told in one piece, and not again as the button changes: see `toast`.
        .role("alert")
        .label(format!("{}. {}", service::LOST, bare(&about)))
        .child(text(service::LOST).key("title").font(type_::STRONG).color(p.t.text).a11y_hidden())
        .child(words.a11y_hidden());
    let alert = row()
        .key("gone")
        .focus_return(page_key(s.active_hub))
        .w_full()
        .max_w(crate::ui::page::PAGE)
        .px(ROW_PAD)
        .py(space::S3)
        .gap(space::S3)
        .radius(p.corner(radius::CARD))
        .fill(p.warn_dot.alpha(0.12))
        .border(p.hair, p.edge(p.warn_dot))
        .child(icon(&icons::ALERT, 16.0).key("icon").color(p.warn).mt(1.0).a11y_hidden())
        .child(labels)
        .child(again);
    Some(col().key("gone-row").w_full().px(space::S6).pt(space::S3).items_center().child(alert))
}
