//! Input devices and shortcuts.

use std::collections::HashMap;

use super::{entries, head};
use crate::metrics::{Action, Call, InputComposeRow, InputDevicesRow, KeysShortcutsRow};
use crate::pages::{Button, Entry, Mark, Series};
use crate::state::{AppState, Field};
use crate::ui::kit::beside;

pub fn devices(s: &AppState) -> Vec<Entry> {
    entries(s, |r: InputDevicesRow| Entry::new(r.id, r.name).value(r.kind.clone()).mark(Mark::Device(r.kind)))
}

/// What a symbol is called that Omarchy has a sequence for, to find it by, and for whoever can't see it. Nothing
/// for other texts, which say it themselves.
pub fn symbol_name(text: &str) -> &'static str {
    // Some ask to be drawn in color, and some leave that open.
    match text.trim_end_matches('\u{fe0f}') {
        "😄" => "Grinning face with smiling eyes",
        "😂" => "Face with tears of joy",
        "😍" => "Smiling face with heart eyes",
        "✌" => "Victory hand",
        "❤" => "Red heart",
        "👍" => "Thumbs up",
        "👎" => "Thumbs down",
        "🖕" => "Middle finger",
        "🤞" => "Crossed fingers",
        "🤘" => "Sign of the horns",
        "😘" => "Face blowing a kiss",
        "🙄" => "Face with rolling eyes",
        "🤤" => "Drooling face",
        "💰" => "Money bag",
        "🎉" => "Party popper",
        "💯" => "Hundred points",
        "🥂" => "Clinking glasses",
        "🙏" => "Folded hands",
        "😉" => "Winking face",
        "👌" => "OK hand",
        "👋" => "Waving hand",
        "💪" => "Flexed biceps",
        "🤯" => "Exploding head",
        "—" => "Em dash",
        _ => "",
    }
}

/// What the Compose key types. Those in the file of whoever sits here can be changed, and come first.
pub fn sequences(s: &AppState) -> Vec<Entry> {
    let own = s.metrics.table::<InputComposeRow>().iter().take_while(|r| r.own).count();
    let mut rows = entries(s, |r: InputComposeRow| {
        let entry =
            Entry::new(r.keys.clone(), r.text.clone()).detail(symbol_name(&r.text)).keys(r.keys.replace(' ', " + "));
        if !r.own {
            return entry;
        }
        let change = Call::new(Action::InputChangeCompose).with("was", r.keys.clone());
        let change =
            Button::run("Change", change.with("keys", r.keys.clone()).with("text", r.text)).of("the sequence for");
        let remove =
            Button::run("Remove", Call::new(Action::InputRemoveCompose).with("keys", r.keys)).of("the sequence for");
        entry
            .button(change.field(Field::new("keys", "Keys")).field(Field::new("text", "Text")))
            .aside(remove.confirm("The keys then no longer type this."))
    });
    if own > 0 && own < rows.len() {
        head(&mut rows, &[(0, "added", "Added sequences"), (own, "other", "Other sequences")]);
    }
    rows
}

pub fn own_shortcuts(_: &AppState) -> Vec<Entry> {
    let entry = |does: &str, keys: &str| Entry::new(keys, does).keys(keys);
    vec![
        entry("Search settings", "/"),
        entry("Search the list on the page", "Ctrl + F"),
        entry("Next page", "Ctrl + J"),
        entry("Previous page", "Ctrl + K"),
        entry("Back", "Alt + Left"),
        entry("Forward", "Alt + Right"),
        entry("Collapse or expand the sidebar", "Ctrl + B"),
        entry("Add or remove a favorite page", "Ctrl + D"),
        entry("Move a favorite page or a dock app", "Alt + Up").keys("Alt + Down"),
        entry("Show keyboard shortcuts", "Ctrl + /"),
        entry("Keep a change that needs confirming", "Ctrl + Enter"),
        entry("Undo the last change", "Ctrl + Z"),
        entry("Redo the last change", "Ctrl + Shift + Z"),
        entry("Move ten steps on a slider or chart", "Shift + Left").keys("Shift + Right"),
        entry("Type a value on a slider", "Enter"),
        entry("Open the right-click menu", "Shift + F10").keys("Menu"),
        entry("Close, or clear the search", "Esc"),
    ]
}

/// What is drawn on a key that is there for one thing alone, for a name of Linux's.
fn media_key(key: &str) -> Option<&'static str> {
    Some(match key {
        "AudioRaiseVolume" => "Volume up",
        "AudioLowerVolume" => "Volume down",
        "AudioMute" => "Mute",
        "AudioMicMute" => "Microphone mute",
        "AudioPlay" => "Play",
        "AudioPause" => "Pause",
        "AudioNext" => "Next track",
        "AudioPrev" => "Previous track",
        "MonBrightnessUp" => "Brightness up",
        "MonBrightnessDown" => "Brightness down",
        "KbdBrightnessUp" => "Keyboard light up",
        "KbdBrightnessDown" => "Keyboard light down",
        "KbdLightOnOff" => "Keyboard light",
        "TouchpadToggle" => "Touchpad",
        "TouchpadOn" => "Touchpad on",
        "TouchpadOff" => "Touchpad off",
        "Display" => "Display",
        "Eject" => "Eject",
        "PowerOff" => "Power",
        _ => return None,
    })
}

/// What is printed on a key.
fn key_name(key: &str) -> &str {
    match key {
        "Alt_L" => "Left Alt",
        "Alt_R" => "Right Alt",
        "Control_L" => "Left Ctrl",
        "Control_R" => "Right Ctrl",
        "Shift_L" => "Left Shift",
        "Shift_R" => "Right Shift",
        "Super_L" => "Left Super",
        "Super_R" => "Right Super",
        other => media_key(other).unwrap_or(other),
    }
}

/// The last of the keys of a shortcut is the one that isn't only held.
fn last_key(keys: &str) -> &str {
    keys.rsplit(" + ").next().unwrap_or(keys)
}

/// What the shortcuts are about, in the order of their list. Those added here come first, and those with keys that
/// already show what they do last.
const GROUPS: [(&str, &str); 15] = [
    ("added", "Added shortcuts"),
    ("clipboard", "Clipboard"),
    ("windows", "Windows"),
    ("window_sizes", "Window sizes"),
    ("window_groups", "Window groups"),
    ("workspaces", "Workspaces"),
    ("displays", "Displays"),
    ("tools", "Menus and tools"),
    ("notifications", "Notifications and reminders"),
    ("capture", "Screenshots and recordings"),
    ("language", "Input language"),
    ("dictation", "Dictation"),
    ("apps", "Apps"),
    ("other", "Other shortcuts"),
    ("special", "Special keys"),
];

/// The place of a shortcut among [`GROUPS`].
fn group(r: &KeysShortcutsRow) -> usize {
    let special = media_key(last_key(&r.keys)).is_some() || r.group.as_deref() == Some("media");
    let about = match r.command {
        Some(_) => "added",
        None if special => "special",
        None => r.group.as_deref().unwrap_or("other"),
    };
    let at = |about| GROUPS.iter().position(|(name, _)| *name == about);
    at(about).or_else(|| at("other")).unwrap_or_default()
}

/// What the desktop does for its keys. Two shortcuts for the same are in one row, if there is room for both.
pub fn shortcuts(s: &AppState) -> Vec<Entry> {
    let mut all = s.metrics.table::<KeysShortcutsRow>();
    tell_once(&mut all);
    all.sort_by_key(group);
    // Where each group begins that has a row of its own.
    let mut begins: Vec<(usize, usize)> = Vec::new();
    let mut rows: Vec<Entry> = Vec::new();
    // Which row has one shortcut for this, and may get another.
    let mut single: HashMap<(String, String), usize> = HashMap::new();
    for r in all {
        // A key such as the right Alt is held itself as it is let go.
        let itself = key_name(last_key(&r.keys)).trim_start_matches("Left ").trim_start_matches("Right ");
        let sided = itself != key_name(last_key(&r.keys));
        let keys = r.keys.split(" + ").filter(|key| !sided || *key != itself).map(key_name);
        let keys = keys.collect::<Vec<_>>().join(" + ");
        let of = group(&r);
        let mut begin = |at: usize| {
            if begins.last().is_none_or(|(last, _)| *last != of) {
                begins.push((of, at));
            }
        };
        if let Some(command) = r.command {
            begin(rows.len());
            rows.push(added_shortcut(Entry::new(r.id, r.does.clone()).keys(keys), r.keys, &r.does, &command));
            continue;
        }
        let what = (r.does.clone(), r.also.clone());
        if let Some(first) = single.remove(&what).map(|i| &mut rows[i]) {
            let both = [first.keys[0].clone(), keys.clone()];
            if beside(&first.title, &both) {
                first.keys = both.into();
                continue;
            }
        }
        begin(rows.len());
        single.insert(what, rows.len());
        let also = if r.also.is_empty() { String::new() } else { format!("Also: {}", r.also) };
        rows.push(Entry::new(r.id, r.does).detail(also).keys(keys));
    }
    gather(&mut rows);
    let groups: Vec<_> = begins.into_iter().map(|(of, at)| (at, GROUPS[of].0, GROUPS[of].1)).collect();
    head(&mut rows, &groups);
    rows
}

/// Leaves one for keys that do several things at once, each of which says what the others do. It is the one that was
/// added here, or else the one that tells the most: what other keys do, too, is told apart by the others.
fn tell_once(all: &mut Vec<KeysShortcutsRow>) {
    let together = |r: &KeysShortcutsRow| {
        let mut does: Vec<_> = r.also.split(", ").chain(r.does.split(", ")).map(str::to_string).collect();
        does.sort();
        (r.keys.clone(), does)
    };
    let mut best: HashMap<_, (_, String)> = HashMap::new();
    for r in all.iter().filter(|r| !r.also.is_empty()) {
        let as_often = all.iter().filter(|other| other.does == r.does).count();
        let rank = (r.command.is_none(), r.group.is_none(), as_often);
        let had = best.entry(together(r)).or_insert_with(|| (rank, r.id.clone()));
        if rank < had.0 {
            *had = (rank, r.id.clone());
        }
    }
    all.retain(|r| r.also.is_empty() || best.get(&together(r)).is_some_and(|(_, id)| *id == r.id));
}

/// Finds the shortcuts that do the same for each of the numbers from 1, with the key of that number: "Switch to
/// workspace 1" to "Switch to workspace 10" say no more than one row with all of these keys.
fn gather(rows: &mut [Entry]) {
    /// Fewer are read as quickly one by one.
    const FEW: usize = 3;
    let mut all: Vec<((String, String), Vec<usize>)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let ([keys], "") = (&row.keys[..], row.detail.as_str()) else { continue };
        let Some((what, number)) = row.title.rsplit_once(' ') else { continue };
        let Some((held, key)) = keys.rsplit_once(" + ") else { continue };
        let of = (what.to_string(), held.to_string());
        let at = all.iter().position(|(other, _)| *other == of);
        let next = at.map_or(1, |at| all[at].1.len() + 1);
        // The key for 10 is 0.
        if number != next.to_string() || key != (next % 10).to_string() || next > 10 {
            continue;
        }
        match at {
            Some(at) => all[at].1.push(i),
            None => all.push((of, vec![i])),
        }
    }
    for ((what, held), those) in all.into_iter().filter(|(_, those)| those.len() >= FEW) {
        let last = those.len();
        let title = format!("{what} 1–{last}");
        let row = Entry::new(format!("{held} {title}"), title).keys(format!("{held} + 1–{}", last % 10));
        for i in those {
            rows[i].series = Series::Later;
            if rows[i].title.ends_with(" 1") {
                rows[i].series = Series::First(Box::new(row.clone()));
            }
        }
    }
}

/// What can be done to a shortcut that was added here.
fn added_shortcut(entry: Entry, keys: String, name: &str, command: &str) -> Entry {
    let change = Call::new(Action::KeysChangeShortcut).with("was", keys.clone()).with("keys", keys.clone());
    let change = Button::run("Change", change.with("name", name).with("command", command)).of("the shortcut for");
    let remove = Button::run("Remove", Call::new(Action::KeysRemoveShortcut).with("keys", keys)).of("the shortcut for");
    let change = change.field(Field::new("keys", "Keys")).field(Field::new("name", "Name"));
    entry
        .detail(command)
        .command()
        .button(change.field(Field::new("command", "Command").long()))
        .aside(remove.confirm("The keys then do nothing until you add a shortcut for them again."))
}
