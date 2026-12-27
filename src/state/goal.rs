//! What Atmos is started for, as it is said on the command line and to a window that is open already.

use crate::Hub;

/// Opens another window all the same.
pub const NEW: &str = "--new-window";

/// Opens the window at its search, for the words after it.
const SEARCH: &str = "search";

#[derive(Clone, PartialEq, Debug)]
pub enum Goal {
    Page(Hub),
    /// The search, with these words in it.
    Search(String),
}

impl Goal {
    /// The page that is named in the arguments, or what is to be searched for.
    pub fn asked_for(args: &[String]) -> Option<Goal> {
        let mut words = args.iter().map(String::as_str).filter(|arg| *arg != NEW);
        match words.next()? {
            // On one line, as it is handed on.
            SEARCH => Some(Goal::Search(words.flat_map(str::split_whitespace).collect::<Vec<_>>().join(" "))),
            first => Hub::from_slug(first).or_else(|| words.find_map(Hub::from_slug)).map(Goal::Page),
        }
    }

    pub fn write(&self) -> String {
        match self {
            Goal::Page(hub) => hub.slug().into(),
            Goal::Search(words) => format!("{SEARCH} {words}"),
        }
    }

    pub fn read(line: &str) -> Option<Goal> {
        match line.strip_prefix(SEARCH).and_then(|rest| rest.strip_prefix(' ')) {
            Some(words) => Some(Goal::Search(words.into())),
            None => Hub::from_slug(line).map(Goal::Page),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_or_a_search_is_asked_for() {
        let asked = |all: &[&str]| Goal::asked_for(&all.iter().map(ToString::to_string).collect::<Vec<_>>());
        let search = |words: &str| Some(Goal::Search(words.into()));
        for all in [&[NEW, "sound"], &["sound", NEW]] {
            assert_eq!(asked(all), Some(Goal::Page(Hub::Sound)));
        }
        assert_eq!(asked(&["search", "sound", NEW]), search("sound"), "a page is searched for, too");
        assert_eq!(asked(&["search", " night\n light"]), search("night light"));
        assert_eq!((asked(&["search"]), asked(&[])), (search(""), None));
    }

    #[test]
    fn what_is_written_is_read() {
        for goal in [Goal::Page(Hub::Sound), Goal::Search(String::new()), Goal::Search("night light".into())] {
            assert_eq!(Goal::read(&goal.write()), Some(goal));
        }
    }
}
