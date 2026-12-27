//! What a row says below its title.

use std::fmt;
use std::ops::Deref;

use crate::phrases::capital;

/// One thing, or several with a dot between two. It knows where each of them ends, as whole ones are left out where
/// there is no room for all.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Detail {
    text: String,
    ends: Vec<usize>,
    /// Where the first of them turns from what was to what is, if it is a change.
    turns: Option<usize>,
}

const BETWEEN: &str = " · ";

/// Between what something was and what it is.
pub(super) const ARROW: &str = " → ";

impl Detail {
    /// From what to what something went.
    pub fn change(was: &str, now: &str) -> Detail {
        Detail { turns: Some(was.len()), ..format!("{was}{ARROW}{now}").into() }
    }

    /// What was, what is, and what else is said after that, if this is a change.
    pub fn went(&self) -> Option<(&str, &str, &str)> {
        let (change, rest) = self.text.split_at(*self.ends.first()?);
        let (was, now) = change.split_at(self.turns?);
        Some((was, &now[ARROW.len()..], rest))
    }

    /// This, and then what else there is to say, if anything.
    pub fn and(mut self, next: impl Into<Detail>) -> Detail {
        let next = next.into();
        if next.is_empty() {
            return self;
        }
        if self.is_empty() {
            return next;
        }
        self.text.push_str(BETWEEN);
        let at = self.text.len();
        self.text.push_str(&next.text);
        self.ends.extend(next.ends.iter().map(|end| at + end));
        self
    }

    /// The same as a sentence would begin.
    pub(in crate::pages) fn capital(self) -> Detail {
        let mut parts = self.parts();
        let first = Detail::from(capital(parts.next().unwrap_or_default()));
        parts.fold(first, Detail::and)
    }

    /// How many things it says.
    pub fn count(&self) -> usize {
        self.ends.len()
    }

    /// The first so many of them, as they are written.
    pub fn first(&self, count: usize) -> &str {
        count.checked_sub(1).map_or("", |last| &self.text[..self.ends[last]])
    }

    /// One of them, counted from 0.
    pub fn part(&self, i: usize) -> &str {
        let from = if i == 0 { 0 } else { self.ends[i - 1] + BETWEEN.len() };
        &self.text[from..self.ends[i]]
    }

    pub fn parts(&self) -> impl DoubleEndedIterator<Item = &str> {
        (0..self.count()).map(|i| self.part(i))
    }
}

impl From<String> for Detail {
    fn from(text: String) -> Detail {
        let ends = if text.is_empty() { Vec::new() } else { vec![text.len()] };
        Detail { text, ends, turns: None }
    }
}

impl From<&str> for Detail {
    fn from(text: &str) -> Detail {
        text.to_string().into()
    }
}

impl From<&String> for Detail {
    fn from(text: &String) -> Detail {
        text.clone().into()
    }
}

impl Deref for Detail {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Detail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq<&str> for Detail {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_knows_where_it_turns() {
        // What a value holds may look like one.
        let change = Detail::from("").and(Detail::change("a → b", "c")).and("undone");
        assert_eq!(change, "a → b → c · undone");
        assert_eq!(change.went(), Some(("a → b", "c", " · undone")));
        assert_eq!(Detail::from("a → b").and(Detail::change("c", "d")).went(), None);
    }

    #[test]
    fn a_detail_knows_its_parts() {
        let nested = Detail::from("two").and("three · as one");
        let all = Detail::from("").and("one").and("").and(nested);
        assert_eq!(all, "one · two · three · as one");
        assert_eq!(all.parts().collect::<Vec<_>>(), ["one", "two", "three · as one"]);
        assert_eq!([all.first(0), all.first(2), all.first(3)], ["", "one · two", &*all]);
        assert_eq!(all.capital(), "One · two · three · as one");
        assert_eq!((Detail::default().count(), Detail::default().capital()), (0, Detail::default()));
    }
}
