//! The search in the sidebar, and those of the lists of a page. atmosd looks for what is typed, and says so again
//! when it finds something else.

use atmos_protocol::view::{Found, Sought};

use super::Feed;

impl Feed {
    /// Searches for this, or nothing any more.
    pub fn search(&mut self, query: Option<&str>) {
        if self.search.as_deref() == query {
            return;
        }
        self.search = query.map(Into::into);
        if query.is_none() {
            self.found = Found::default();
        }
        if let Some(peer) = &self.peer {
            peer.search(query);
        }
    }

    /// What the search has found last, which may still be for fewer letters.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// Searches a list of the open page for this, or for nothing any more.
    pub fn seek(&mut self, list: &str, query: &str) {
        if self.seeking.get(list).map_or("", String::as_str) == query {
            return;
        }
        if query.is_empty() {
            self.seeking.remove(list);
            self.sought.remove(list);
        } else {
            self.seeking.insert(list.into(), query.into());
        }
        if let Some(peer) = &self.peer {
            peer.seek(list, query);
        }
    }

    /// Takes in what the search of a list has found, unless that is over.
    pub(super) fn hear_sought(&mut self, sought: Sought) -> bool {
        let wanted = self.seeking.contains_key(&sought.list);
        if wanted {
            self.sought.insert(sought.list.clone(), sought);
        }
        wanted
    }

    /// What the search of a list has found last. None while nothing is searched for, or nothing is known of it.
    pub fn sought(&self, list: &str) -> Option<&Sought> {
        self.sought.get(list)
    }
}
