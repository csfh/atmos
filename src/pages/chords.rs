//! Key combinations as people write them, to find the shortcut that has them.

use rune::tok::space;

use crate::phrases::raised;
use crate::theme::type_;

/// The shortcuts of the window itself that are also told beside what they do.
pub mod own {
    pub const BACK: &str = "Alt + Left";
    pub const FORWARD: &str = "Alt + Right";
    pub const SIDEBAR: &str = "Ctrl + B";
    pub const FAVORITE: &str = "Ctrl + D";
    pub const UNDO: &str = "Ctrl + Z";
    pub const REDO: &str = "Ctrl + Shift + Z";
}

/// The keys that a search asks for, by the names they have here.
pub struct Chord(Vec<String>);

const HELD: [&str; 4] = ["super", "ctrl", "alt", "shift"];
const ARROWS: [&str; 4] = ["left", "right", "up", "down"];

impl Chord {
    /// Of more than one key, some of them held: "super shift s", "Win+Return" or "ctrl-alt-del". "Control" alone
    /// may as well be a word.
    pub fn of(query: &str) -> Option<Chord> {
        let chord = Chord::keys(query);
        (chord.0.len() > 1 && chord.0.iter().any(|key| HELD.contains(&key.as_str()))).then_some(chord)
    }

    /// Of one key, for what is found by no word: "escape".
    pub fn single(query: &str) -> Option<Chord> {
        Some(Chord::keys(query)).filter(|chord| chord.0.len() == 1)
    }

    fn keys(query: &str) -> Chord {
        let query = query.to_lowercase();
        // The minus is a key too, where it stands alone.
        let split = |part: &str| match part {
            "-" => vec![part.to_string()],
            _ => part.split('-').filter(|key| !key.is_empty()).map(str::to_string).collect(),
        };
        let parts = query.split(|c: char| c.is_whitespace() || c == '+').filter(|part| !part.is_empty());
        let mut keys: Vec<_> = parts.flat_map(split).map(|key| called(&key).to_string()).collect();
        let mut seen = Vec::new();
        keys.retain(|key| {
            !seen.contains(key) && {
                seen.push(key.clone());
                true
            }
        });
        Chord(keys)
    }

    /// How well a shortcut like "Super + Shift + S" fits, from 0: just these keys, more than these, or one that
    /// only begins like that. None when it doesn't.
    pub fn rank(&self, shortcut: &str) -> Option<usize> {
        let shortcut = shortcut.to_lowercase();
        let keys: Vec<&str> = shortcut.split(" + ").flat_map(str::split_whitespace).collect();
        let all = |is: fn(&str, &str) -> bool| self.0.iter().all(|asked| keys.iter().any(|key| is(asked, key)));
        let is = |asked: &str, key: &str| asked == key || asked == "arrow" && ARROWS.contains(&key);
        let begins = |asked: &str, key: &str| asked == key || asked.chars().count() > 1 && key.starts_with(asked);
        match () {
            () if all(is) => Some(usize::from(keys.len() != self.0.len())),
            () if all(begins) => Some(2),
            () => None,
        }
    }

    /// Whether these can only be keys, and no words: then a combination that nothing has is free.
    pub fn is_sure(&self) -> bool {
        let numbered = |key: &str| key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok());
        self.0.iter().all(|key| HELD.contains(&key.as_str()) || key.chars().count() == 1 || numbered(key))
    }
}

/// `win+shift f7` as "Super + Shift + F7", if it is held keys and one more, and nothing else.
pub fn combination(query: &str) -> Option<String> {
    const NAMED: [&str; 13] = [
        "enter",
        "space",
        "tab",
        "esc",
        "backspace",
        "delete",
        "insert",
        "home",
        "end",
        "print",
        "menu",
        "pageup",
        "pagedown",
    ];
    let chord = Chord::of(query)?;
    let (held, others): (Vec<_>, Vec<_>) = chord.0.iter().map(String::as_str).partition(|key| HELD.contains(key));
    let [key] = others[..] else { return None };
    if !chord.is_sure() && !NAMED.contains(&key) && !ARROWS.contains(&key) {
        return None;
    }
    let key = match key {
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        key => raised(key),
    };
    let held = HELD.iter().filter(|key| held.contains(key)).map(|key| raised(key));
    Some(held.chain([key]).collect::<Vec<_>>().join(" + "))
}

/// [`combination`], if the query can't be about anything else: "control s" may become "control sound", and
/// "ctrl s" or "control+s" won't.
pub fn only_keys(query: &str) -> Option<String> {
    const WORDS: [&str; 7] = ["command", "control", "logo", "meta", "mod", "option", "windows"];
    let is_word = |part: &str| WORDS.contains(&part.to_lowercase().as_str());
    combination(query).filter(|_| query.contains('+') || !query.split_whitespace().any(is_word))
}

/// What a key is called here that has another name elsewhere, or a sign.
fn called(key: &str) -> &str {
    match key {
        "win" | "windows" | "meta" | "cmd" | "command" | "mod" | "logo" => "super",
        "control" | "strg" => "ctrl",
        "option" | "opt" => "alt",
        "return" => "enter",
        "escape" => "esc",
        "del" => "delete",
        "spacebar" => "space",
        "prtsc" | "prtscn" | "printscreen" => "print",
        "arrows" => "arrow",
        "click" => "button",
        "wheel" => "scroll",
        "comma" => ",",
        "period" | "dot" => ".",
        "slash" => "/",
        "minus" => "-",
        "plus" | "equals" | "equal" => "=",
        "backtick" | "grave" => "`",
        _ => key,
    }
}

/// The keys of a Compose sequence typed as "space n" or "omw", as the list has them.
pub fn sequence(typed: &str) -> Vec<String> {
    let keys = typed.split_whitespace().flat_map(|part| {
        let named =
            ["Space", "Up", "Down", "Left", "Right", "Tab"].into_iter().find(|key| key.eq_ignore_ascii_case(part));
        named.map_or_else(|| part.chars().map(String::from).collect(), |key| vec![key.to_string()])
    });
    keys.collect()
}

/// How high a key is, and how wide at least.
pub const CAP: f32 = 20.0;

/// The room beside the name of a key.
pub const CAP_PAD: f32 = 5.0;

/// The keys of a shortcut written like "Super + AudioMute", as people know them.
pub fn keys_of(shortcut: &str) -> Vec<String> {
    let spaced = |key: &str| {
        let mut out = String::new();
        for c in key.chars() {
            if c.is_ascii_uppercase() && out.ends_with(|last: char| last.is_ascii_lowercase()) {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };
    shortcut.split(" + ").map(spaced).collect()
}

/// Whether these shortcuts leave their row enough room for its whole name, also in the narrowest window.
pub fn beside(name: &str, all: &[String]) -> bool {
    /// How wide what is in a row is there, but for the gap between the name and the keys.
    const ROOM: f32 = 396.0;
    let cap = |key: &String| (rune::text::advance(key, type_::CAPTION).ceil() + 2.0 * CAP_PAD).max(CAP) + space::S1;
    let caps: f32 = all.iter().flat_map(|shortcut| keys_of(shortcut)).map(|key| cap(&key)).sum();
    let or = rune::text::advance("or", type_::HINT).ceil() + 2.0 * space::S2;
    rune::text::advance(name, type_::STRONG).ceil() + caps + or * all.len().saturating_sub(1) as f32 <= ROOM
}

#[cfg(test)]
mod tests {
    use super::{combination, only_keys};
    use crate::pages::{Entry, sought};

    #[test]
    fn a_combination_is_written_as_in_the_list() {
        for (query, written) in [
            ("super+f7", Some("Super + F7")),
            ("shift win home", Some("Super + Shift + Home")),
            ("ctrl-alt-del", Some("Ctrl + Alt + Delete")),
            ("alt ,", Some("Alt + ,")),
            ("super", None),
            ("super shift", None),
            ("super a b", None),
            ("control sound", None),
            ("window", None),
        ] {
            assert_eq!(combination(query).as_deref(), written, "{query}");
        }
        for (query, only) in
            [("ctrl s", true), ("Control+S", true), ("control s", false), ("windows l", false), ("win l", true)]
        {
            assert_eq!(only_keys(query).is_some(), only, "{query}");
        }
    }

    #[test]
    fn a_shortcut_is_found_by_its_keys() {
        let rows = [
            ("Select all", "Super + A"),
            ("Universal copy", "Super + C"),
            ("Tiled full screen", "Super + Ctrl + F"),
            ("Full screen", "Super + F"),
            ("Terminal", "Super + Enter"),
            ("Dismiss notification", "Super + ,"),
            ("Narrower", "Super + -"),
            ("Focus on left window", "Super + Left"),
            ("Move window", "Super + Left button"),
            ("Louder in small steps", "Alt + Volume up"),
            ("Cancel", "Esc"),
            ("Control notifications", "Super + Ctrl + ,"),
            ("Assistant", "Super + Copilot"),
        ];
        let rows = rows.map(|(does, keys)| Entry { title: does.into(), keys: vec![keys.into()], ..Entry::default() });
        let found = |query: &str| -> Vec<&str> { sought(&rows, query).iter().map(|row| row.title.as_str()).collect() };
        let full = ["Full screen", "Tiled full screen"];
        for query in ["super f", "super+f", "super + f", "win-f", "f super", "meta f"] {
            assert_eq!(found(query), full, "{query}");
        }
        assert_eq!(found("super a"), ["Select all"]);
        assert_eq!(found("super return"), ["Terminal"]);
        assert_eq!(found("super comma"), ["Dismiss notification", "Control notifications"]);
        assert_eq!(found("super minus"), ["Narrower"]);
        assert_eq!(found("super+-"), ["Narrower"]);
        assert_eq!(found("super arrow"), ["Focus on left window", "Move window"]);
        assert_eq!(found("super left"), ["Focus on left window", "Move window"]);
        assert_eq!(found("super left click"), ["Move window"]);
        assert_eq!(found("alt volume up"), ["Louder in small steps"]);
        assert_eq!(found("escape"), ["Cancel"]);
        // A combination that is free.
        assert!(found("super shift s").is_empty() && found("alt f4").is_empty());
        // Words are still words, also half typed.
        assert_eq!(found("super copy"), ["Universal copy"]);
        assert_eq!(found("super cop"), ["Assistant", "Universal copy"]);
        assert_eq!(found("control"), ["Control notifications"]);
        assert_eq!(found("full screen"), ["Tiled full screen", "Full screen"]);
    }
}
