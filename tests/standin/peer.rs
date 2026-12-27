//! What the window asks of it.

use std::collections::BTreeMap;
use std::time::Duration;

use atmos::Hub;
use atmos::feed::{Fetched, JOBS, News, Peer, QUESTIONS};
use serde_json::{Value as Json, json};

use super::{Inner, Standin};

impl Peer for Standin {
    fn show(&self, page: Hub) {
        let mut inner = self.0.borrow_mut();
        inner.news.retain(|news| !matches!(news, News::Page(_) | News::Charts(_) | News::Sought(_)));
        inner.page = Some(page.slug());
        inner.tell(&json!({"op": "pages.open", "key": page.slug()}));
    }

    fn search(&self, query: Option<&str>) {
        let op = if query.is_some() { "search.open" } else { "search.close" };
        let mut inner = self.0.borrow_mut();
        inner.query = query.map(Into::into);
        inner.tell(&json!({"op": op, "key": query.unwrap_or_default()}));
    }

    fn seek(&self, list: &str, query: &str) {
        self.0.borrow_mut().tell(&json!({"op": "pages.search", "key": list, "value": query}));
    }

    fn pictures(&self, files: &BTreeMap<String, String>) -> bool {
        let mut inner = self.0.borrow_mut();
        inner.awaited.extend(files.keys().cloned());
        inner.hand_out();
        !inner.gone
    }

    fn keep_window(&self, _: &str) -> bool {
        !self.0.borrow().gone
    }

    fn send(&self, body: &Json) -> bool {
        let mut inner = self.0.borrow_mut();
        if inner.gone {
            return false;
        }
        if body["op"] == "pages.near" {
            inner.near = body["names"].as_array().unwrap().iter().map(|page| page.as_str().unwrap().into()).collect();
            return true;
        }
        match body["id"].as_u64().unwrap_or_default() {
            id if (QUESTIONS.into()..JOBS.into()).contains(&id) => {
                inner.catch_up();
                inner.write(body);
                inner.hear_until(|_| true);
            }
            id => {
                inner.tell(&json!({"id": id, "op": "machine.asked", "value": body}));
                inner.requests.push(body.clone());
            }
        }
        true
    }

    fn wait(&self, _: Duration) -> bool {
        let inner = self.0.borrow();
        !inner.news.is_empty() || inner.stale && !inner.gone
    }

    fn take(&self) -> Vec<News> {
        let mut inner = self.0.borrow_mut();
        inner.catch_up();
        std::mem::take(&mut inner.news)
    }
}

impl Inner {
    /// Gives the window the pictures that it waits for, as far as a test has any. The others are still on their way.
    pub(super) fn hand_out(&mut self) {
        let here = |file: &String| {
            let picture = self.pictures.get(file)?;
            let version = picture.as_ref().map(|data| format!("{data:x?}")).unwrap_or_default();
            Some((file.clone(), Fetched { version, data: picture.clone() }))
        };
        let all: BTreeMap<_, _> = self.awaited.iter().filter_map(here).collect();
        if !all.is_empty() {
            self.awaited.clear();
            self.news.push(News::Pictures(Some(all)));
        }
    }
}
