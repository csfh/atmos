//! The rows of one entry of a list.

use std::borrow::Cow;

use rune::tok::space;
use rune::{El, Side, el, icon, row, text};

use super::beside::{AMOUNT, AROUND, Beside, MORE_EDGE, SWITCH_ROOM, VALUE_ROOM};
use super::buttons::{SHOW, acts, ask_first, more_key, mute_button, press, shows};
use super::lists::HEADING;
use super::long_list::heir;
use crate::hub::Hub;
use crate::metrics::{Call, Metric, Offered, State};
use crate::pages::{self, Does, Entry, Mark};
use crate::state::AppState;
use crate::theme::{radius, type_};
use crate::ui::icons;
use crate::ui::kit::{
    self, CONTROL, COPY_EDGE, ICON, ICON_GAP, Moving, Pressed, Progress, ROW_PAD, TIP_DELAY, Ui, Weight, absent_row,
    app_icon, button, by_keys, change_within, code_within, copy_button, faint, folder_within, heard, item_row,
    level_row, marked, meter, parts_within, passage, picker, problem_row, safe, said_width, setting_row, shortcuts,
    skeleton_row, slider, switchable, tipped, toggle_switch, typed_value, value_box, value_within,
};

/// What a switch or a picker is called where its row isn't seen.
fn called(what: &str, name: &str) -> String {
    if what.is_empty() { name.into() } else { format!("{what}: {name}") }
}

/// What an entry is known by: the icon of an app, or a drawing of what kind of thing it is.
pub(super) fn mark(u: &Ui, mark: &Mark) -> El {
    let p = u.p;
    let place = row().key("icon").size(ICON, ICON).center().a11y_hidden();
    let mut unlit = None;
    let glyph = match mark {
        Mark::Wifi(strength) => {
            unlit = Some(&icons::NETWORK);
            icons::wifi(*strength)
        }
        Mark::App(file) => {
            if let Some(place) = app_icon(u.s, file, place.clone()) {
                return place;
            }
            &icons::APPLICATIONS
        }
        Mark::Page(hub) => icons::hub(*hub),
        Mark::Reach { open: true } => &icons::GLOBE,
        Mark::Reach { open: false } => &icons::DISPLAYS,
        Mark::Device(kind) => icons::device(kind).unwrap_or(match u.s.active_hub {
            Hub::Bluetooth => &icons::BLUETOOTH,
            Hub::Disks => &icons::DISKS,
            _ => &icons::INPUT,
        }),
    };
    place
        .radius(p.corner(radius::CONTROL))
        .fill(p.t.control_track)
        // The waves that are missing, so that a weak network looks like one and not like a small icon.
        .children(unlit.map(|all| icon(all, 16.0).key("unlit").absolute(6.0, 6.0).color(p.t.text_secondary.alpha(0.3))))
        .child(icon(glyph, 16.0).key("glyph").color(p.t.text_secondary))
}

/// The row of a slider that each entry of a list has, by the name and the icon of that.
fn slide_row(
    u: &Ui,
    key: &str,
    slide: &pages::Slide,
    (name, icon): (&str, Option<El>),
    (about, explained): (&str, Option<&str>),
    progress: &Progress,
) -> El {
    let (s, p, metric) = (u.s, u.p, slide.lever.metric);
    let Some(value) = slide.value else {
        let table = s.metrics.get(Metric::DisplaysLight);
        if table.state == State::Pending && !s.alone() {
            return skeleton_row(u, metric, slide.label, "");
        }
        return absent_row(u, key, slide.label, slide.none);
    };
    let (title, label) = match slide.label {
        "" => (name, slide.lever.called(name)),
        own => (own, format!("{own}: {name}")),
    };
    let shown = s.moved(&slide.lever).unwrap_or(value);
    let held = s.hand.drag.as_ref().is_some_and(|(of, _)| *of == slide.lever);
    let said = slide.lever.write(shown);
    // As it was asked for, and not only once that is done.
    let mute = slide.mute.as_ref().map(|(on, flip)| match s.metrics.asked(flip).map(Call::turns_on) {
        Some(now) if now != *on => (now, flip.opposite()),
        _ => (*on, flip.clone()),
    });
    let muted = mute.as_ref().is_some_and(|(on, _)| *on);
    let control = slider(p, u.slider_width(), slide.lever.clone(), &label, shown, &said, (held, muted));
    let lever = slide.lever.clone();
    let about_it = label.clone();
    let value = typed_value(u, key, &said).pressed(move |s: &mut AppState| s.ask_value(&lever, &about_it));
    let value = value_box(value.a11y_hidden()).w(said_width(metric)).min_w(said_width(metric));
    let control = control.description(if muted { format!("Muted. {about}") } else { about.to_string() });
    let mute = mute.map(|(on, flip)| u.served(&format!("{key} mute"), mute_button(u, key, name, on, flip)));
    let control = row().key("control").gap(space::S3).center_y().children(mute).child(control).child(value);
    let control = u.needs_service(key, control);
    let row = match slide.label {
        "" if explained.is_some() => setting_row(p, key, title, explained.unwrap_or_default(), progress, control),
        // It isn't one of our names, and can be of any length.
        "" => item_row(u, key, icon, (title, "", "", ""), "", progress, (control, false)),
        _ => setting_row(p, key, title, "", progress, control),
    };
    level_row(u, key, &slide.lever, &label, shown, row)
}

/// The rows of one of these entries.
pub(super) fn entry_rows(u: &Ui, list: &str, entries: &[&Entry], i: usize, beside: Beside) -> Vec<El> {
    let (s, p, entry) = (u.s, u.p, entries[i]);
    let typed = beside.typed;
    if entry.heads {
        let words = text(&entry.title).key("heading").role("heading").level(3).font(type_::SECTION);
        let line = row().key(safe(&format!("{list} {}", entry.key))).w_full().h(HEADING).px(ROW_PAD).pb(space::S2);
        return vec![line.items_end().child(words.color(p.t.text_secondary))];
    }
    // Devices and programs may tell no name. The buttons must still say what they are for.
    let title = if entry.title.trim().is_empty() { "No name" } else { entry.title.as_str() };
    let key = format!("{list} {}", entry.key);
    let (name, progress) = (entry.name(), Progress::of(u, entry.work_keys()));
    let about = progress.about(&entry.detail);
    if let Some(slide) = entry.slide.as_ref().filter(|slide| slide.label.is_empty()) {
        let icon = entry.mark.as_ref().map(|of| mark(u, of));
        let explained = entry.explains.then_some(&*entry.detail);
        let row = slide_row(u, &safe(&key), slide, (title, icon), (&about, explained), &progress);
        return vec![row.focus_return(heir(s, list, &entries[..i], &entries[i + 1..]).as_str())];
    }

    let mut control = row().key("control").gap(space::S2).center_y().shrink().min_w(0.0);
    // "1 crash" and "2 crashes" say what they are, below "Crashes".
    let counts = |column: &str, value: &str| {
        let last = value.rsplit(' ').next().unwrap_or_default();
        !last.is_empty() && column.to_lowercase().starts_with(last)
    };
    let told = |words: El, column: Option<&str>, value: &str| match column.filter(|column| !counts(column, value)) {
        Some(column) => words.label(format!("{column}: {value}")),
        None => words,
    };
    if entry.switch.is_none() {
        // As its value does. A switch slides, though, and what is beside one hardly ever changes.
        control = control.instant_changes();
    }
    let value_shown = beside.value_of(u, entry);
    if !entry.value.is_empty() {
        let color = if entry.alert { p.danger } else { p.t.text_secondary };
        let words = (&*entry.value, &*value_shown, &*entry.exact);
        let value = value_within(u, &safe(&key), words, !entry.versioned, typed).color(color);
        let value = told(value, beside.names[0], &entry.value);
        let room = VALUE_ROOM - if entry.amount.is_some() { AMOUNT + space::S2 } else { 0.0 };
        let after = match entry.exact.is_empty() && !beside.both {
            false => beside.room_after(entry),
            // Further from a button than buttons are from each other, as in lists that are compared.
            true if entry.amount.is_none() && entry.level.is_none() && Beside::buttons_of(entry) > 0.0 => space::S2,
            true => 0.0,
        };
        control = control.child(value_box(value).max_w(room).mr(after));
    }
    if let Some(amount) = &entry.amount {
        let words = marked(p, amount, typed, 1).key("words").font(type_::VALUE).color(p.t.text_secondary);
        let words = told(words, beside.names[1], amount);
        let amount = row().key("amount-box").w(AMOUNT).justify_end().children((!amount.is_empty()).then_some(words));
        control = control.child(amount.mr(beside.room_after(entry)));
    }
    // After the value, whose length differs, so that the bars of a list line up.
    if let Some((level, width)) = entry.level.zip(u.level_width(beside.after())) {
        control = control.child(row().key("level-box").w(width).child(meter(p, &name, level)));
    }
    if !entry.keys.is_empty() {
        control = control.child(shortcuts(p, &entry.keys, typed));
    }
    for (i, b) in entry.buttons.iter().enumerate() {
        let button = press(u, &format!("{key} button {i}"), &name, b, Weight::Quiet);
        control = control.child(button.description(about.clone()));
    }
    if let Some((home, sought)) = entry.leads.clone() {
        let own = safe(&format!("{key} show"));
        let show = button(p, &own, SHOW, Weight::Quiet, true).label(format!("Show: {name}"));
        control = control.child(show.description(about.clone()).pressed(shows(own, home, sought)));
    }
    let pressed = !entry.buttons.is_empty() || entry.leads.is_some();
    let (does, other) = entry.copied();
    // A value is copied as it is.
    let other = if entry.copies.is_empty() { kit::bare(other) } else { other.into() };
    let copied = (entry.title.as_str(), (does, &*other));
    // Only those of the dock can be moved. This is where it is among them.
    let ids: Vec<&String> = entries.iter().filter(|of| entry.moves && of.moves).map(|of| &of.key).collect();
    let at = ids.iter().position(|id| **id == entry.key).unwrap_or(0);
    let does = acts(u, &key, entry);
    let offers = match entry.docks {
        _ if entry.moves => kit::dock_offers(u, (&entry.key, at, ids.len()), copied, does),
        true => kit::app_offers(u, &entry.key, copied, does),
        false => kit::entry_offers(copied, does),
    };
    let offers = if entry.hides() { kit::hiding(offers, &entry.copies) } else { offers };
    // Bars and buttons line up with those that have one after them.
    let keeps_room = beside.more && (entry.level.is_some() || pressed && !beside.both);
    if entry.has_more() {
        control = control.child(kit::more_button(u, &safe(&key), &more_key(&key), &name, offers.clone()));
    } else if keeps_room {
        control = control.child(el().key("no-more").w(CONTROL).a11y_hidden());
    }
    let last = if entry.has_more() || keeps_room { Some(MORE_EDGE) } else { pressed.then(|| -p.quiet_reach()) };
    if let Some(edge) = last.filter(|_| entry.picks.is_empty() && entry.switch.is_none()) {
        // The word or the dots end where the values and buttons of other rows do, not the room around them.
        control = control.mr(if beside.both { SWITCH_ROOM } else { edge });
    }
    if beside.both && entry.buttons.is_empty() && entry.switch.is_none() {
        // Below what stands over the switches it would seem to be about that.
        control = control.mr(SWITCH_ROOM);
    }
    if !entry.copies.is_empty() {
        let hides = entry.hides();
        let after = if hides { format!("{name} copied for 1 minute") } else { format!("{name} copied") };
        let named = [&*format!("Copy: {name}"), &*after];
        // Not told its value, which may be thousands of letters.
        control = control.child(copy_button(u, &safe(&key), named, "", (&entry.copies, hides))).mr(COPY_EDGE);
    }
    let pick = |pick: &pages::Pick| {
        // As it was chosen, and not only once that is done.
        let mut chosen = pick.clone();
        let choice = |option: &Offered| (pick.choose)(&option.value);
        if let Some(asked) = pick.options.first().and_then(|any| s.metrics.asked(&choice(any)))
            && let Some(option) = pick.options.iter().find(|option| choice(option) == *asked)
        {
            chosen.now = option.value.clone();
        }
        let now = chosen.now.clone();
        let run = move |s: &mut AppState, value: &str| {
            if value != chosen.now {
                s.run(&(chosen.choose)(value));
            }
        };
        // Every row of the list has one of this name.
        let label = called(pick.label, &name);
        let own = if pick.label.is_empty() { key.clone() } else { format!("{key} {}", pick.label) };
        let picker = picker(u, &own, &label, &pick.options, &now, run);
        u.needs_service(&safe(&format!("{own}-trigger")), picker.description(about.clone()))
    };
    // One picker fits beside the name. More get a line each.
    let several = entry.picks.len() > 1;
    if let [only] = &entry.picks[..] {
        // In a very narrow row it gives way before the switch after it leaves the card, by as much as the others.
        // Settings of a device aren't compared with each other, so each stands at the end of its row.
        let switches = beside.switches && !entry.explains;
        let room = u.left_beside(if switches { SWITCH_ROOM } else { 0.0 });
        control = control.child(pick(only).w(u.control_width().min(room)).shrink().min_w(0.0));
        if switches && entry.switch.is_none() && entry.locked.is_none() {
            // Where others have their switch, so that the pickers of the list line up.
            control = control.mr(SWITCH_ROOM);
        }
    }
    // With nothing else to press, the row is the switch, as that of a setting is. Beside a button, a
    // miss would switch something.
    let troubled = entry.alert && entry.value.is_empty();
    let whole =
        entry.switch.is_some() && entry.buttons.is_empty() && entry.picks.is_empty() && !entry.has_more() && !troubled;
    let flips = |e: El, key: &str, what: &'static str, on: bool, flip: &Call| {
        let (own, flip, of) = (key.to_string(), flip.clone(), name.to_string());
        // Only on the way that it asks about.
        let asks = entry.asks.clone().filter(|b| matches!(&b.does, Does::Run(call) if *call == flip));
        let flip = move |s: &mut AppState| {
            s.note_focus(Some(&own));
            match &asks {
                Some(asks) => ask_first(s, &of, asks),
                None => s.run(&flip),
            }
        };
        switchable(e, p, &called(what, &name), on, flip).description(about.clone())
    };
    let holder = |key: &str, on: bool| {
        let holder = row().key(key.to_string()).padding(AROUND).radius(14.0);
        // The switch lines up with those of other rows, not the room to press around it.
        u.fades(holder.mr(-AROUND).child(toggle_switch(p, key, on)))
    };
    if let Some((what, first)) = entry.locked {
        let key = safe(&format!("{key} switch"));
        let switch = holder(&key, false);
        let switch = if s.alone() { switch } else { faint(switch) };
        let switch = switch.role("switch").checked(false).disabled(true);
        let switch = switch.label(format!("{what}: {name}")).description(first);
        // What is disabled doesn't hear the pointer.
        let around = safe(&format!("{key} locked"));
        control =
            control.child(tipped(u, row().key(around.clone()).child(switch), &around, first, (Side::Top, TIP_DELAY)));
    }
    // As it was flipped, and not only once that is done.
    let switch = entry.switch.as_ref().map(|(what, on, flip)| match s.metrics.asked(flip).map(Call::turns_on) {
        Some(now) if now != *on => (*what, now, flip.opposite()),
        _ => (*what, *on, flip.clone()),
    });
    if let Some((what, on, flip)) = &switch {
        let on = *on;
        let key = safe(&format!("{key} switch"));
        let holder = holder(&key, on);
        let switch = if whole { holder } else { u.served(&key, flips(holder, &key, what, on, flip)) };
        // One without a name of its own is called as its row.
        control = control.child(match *what {
            "" => switch,
            what => tipped(u, switch, &key, what, (Side::Top, TIP_DELAY)),
        });
    }

    let moving = entry.moves.then(|| {
        let keys = ids.iter().map(|id| safe(&format!("{list} {id}"))).collect();
        let all: Vec<String> = ids.into_iter().cloned().collect();
        Moving::of(u, keys, move |s: &mut AppState, at, to| s.move_app(&all[at], to))
    });
    let icon = entry.mark.as_ref().map(|of| mark(u, of));
    let icon = match &moving {
        Some(moving) => icon.map(|icon| moving.handle(u, at, icon)),
        None => icon,
    };
    let row = if troubled {
        problem_row(p, &safe(&key), icon, (title, &entry.detail), typed, &progress, control)
    } else if entry.explains {
        setting_row(p, &safe(&key), title, &entry.detail, &progress, control)
    } else {
        let detail = entry.detail.as_str();
        // What is beside it is as wide as it says.
        let bar = entry.level.zip(u.level_width(beside.after())).filter(|_| entry.buttons.is_empty());
        let value = rune::text::advance(&entry.value, type_::VALUE).ceil();
        let code = if !detail.is_empty() && entry.copies == entry.detail { detail } else { &entry.code };
        let marked = icon.as_ref().map_or(0.0, |_| ICON + ICON_GAP);
        let (shown, room) = match bar {
            Some((_, width)) => {
                let room = u.name_beside(value + space::S2 + width + beside.after());
                (parts_within(detail, room), Some(room))
            }
            None if !entry.exact.is_empty() => {
                let room = u.name_beside(marked + value + (beside.buttons - space::S2).max(0.0));
                (change_within(detail, room), Some(room))
            }
            None if entry.placed => {
                // Its share changes all the time, and the folder isn't to change with that.
                let share = rune::text::advance("100.0%", type_::VALUE).max(value);
                let room = u.name_beside(ICON + ICON_GAP + share + 2.0 * space::S2 + AMOUNT + beside.buttons);
                (folder_within(detail, room), Some(room))
            }
            None if entry.keys.is_empty() && entry.picks.is_empty() => {
                let room = u.name_beside(marked + beside.taken_by(entry, &value_shown));
                (code_within(detail, code, room), Some(room))
            }
            None => (Cow::Borrowed(detail), None),
        };
        // What is searched for has to be seen.
        let shown = match room.filter(|_| !typed.trim().is_empty()) {
            Some(room) => {
                let font = if code == detail { type_::CODE } else { type_::HINT };
                // What is still too long is cut off somewhere.
                let whole = |words, font| if rune::text::advance(words, font) <= room { words } else { "" };
                let seen = [whole(title, type_::STRONG), &entry.value, whole(&shown, font)];
                let found = passage(detail, &seen, typed, room, font);
                found.map_or(shown, Cow::Owned)
            }
            None => shown,
        };
        let words = (title, detail, &*shown, code);
        // The keys of a shortcut have a letter, and not its name.
        let typed = if !entry.keys.is_empty() && pages::only_keys(typed).is_some() { "" } else { typed };
        item_row(u, &safe(&key), icon, words, typed, &progress, (control, whole))
    };
    let row = if s.arrival.sought.as_ref() == Some(&key) { row.fill(p.selected) } else { row };
    let row = match &switch {
        Some((what, on, flip)) if whole => {
            let row = flips(row, &safe(&key), what, *on, flip);
            u.served(&safe(&key), row)
        }
        _ => row,
    };
    // Whoever looks one up or types it into a terminal needs its name as it is.
    let own = safe(&key);
    let row = kit::about(u, &own, offers, row);
    let mut out = match moving {
        Some(moving) => {
            u.lines.replace(moving.lines.clone());
            let (id, of) = (entry.key.clone(), own.clone());
            let row = row.on_key(by_keys(move |s, by, tx| {
                if let Some(to) = at.checked_add_signed(by) {
                    s.move_app(&id, to);
                    tx.scroll_into_view(of.clone());
                }
            }));
            let said = s.hand.moved_app.as_ref().filter(|(id, _)| *id == entry.key).map(|(_, said)| said.clone());
            vec![moving.place(p, at, row.child(heard(said.unwrap_or_default())))]
        }
        None => vec![row],
    };
    if several {
        for one in &entry.picks {
            // Who searched for it is led to the first.
            let key = if i == 0 { format!("{list} {}", one.label) } else { format!("{key} {} row", one.label) };
            let row = setting_row(p, &safe(&key), one.label, "", &Progress::default(), pick(one));
            out.push(if s.arrival.sought.as_ref() == Some(&key) { row.fill(p.selected) } else { row });
        }
    }
    if let Some(slide) = &entry.slide {
        // Who searched for it is led to the first.
        let metric = slide.lever.metric.name();
        let key = if i == 0 { metric.to_string() } else { format!("{metric} {}", slide.lever.item) };
        let row = slide_row(u, &safe(&key), slide, (&name, None), (&about, None), &Progress::default());
        out.push(if i == 0 && s.arrival.sought.as_deref() == Some(metric) { row.fill(p.selected) } else { row });
    }
    if entry.pressable() {
        let heir = heir(s, list, &entries[..i], &entries[i + 1..]);
        out = out.into_iter().map(|row| row.focus_return(heir.as_str())).collect();
    }
    out
}
