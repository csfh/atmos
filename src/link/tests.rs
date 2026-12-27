use serde_json::json;

use super::messages::{Message, understand};
use super::{Chosen, Inner, News};
use crate::metrics::{Metric, Reading, State};

fn reading(at: i64) -> News {
    News::Reading(Metric::CpuUsage, Reading { state: State::Ok, at, ..Reading::default() })
}

#[test]
fn uncollected_news_does_not_pile_up() {
    let mut inner = Inner::default();
    for at in 0..5000 {
        inner.push(reading(at));
        inner.push(News::Reading(Metric::CpuThreadUsage, Reading::default()));
        inner.push(News::Lost("gone".into()));
    }
    assert_eq!(inner.news.len(), 3);
    assert!(matches!(inner.news.last(), Some(News::Lost(_))));

    // A reading after a loss is what counts.
    inner.push(reading(9000));
    assert!(matches!(inner.news.last(), Some(News::Reading(Metric::CpuUsage, r)) if r.at == 9000));
    assert_eq!(inner.news.len(), 3);
}

/// Only without a dialog is a path typed. Whoever closed it is told nothing, and what can't be used says why.
#[test]
fn an_answer_tells_what_came_of_a_dialog() {
    let refused = |code: &str| json!({"id": 8, "ok": false, "error": {"code": code, "message": "no"}});
    for (sent, want) in [
        (json!({"id": 8, "ok": true, "result": {"path": "/a b"}}), Chosen::Path("/a b".into())),
        (refused("dismissed"), Chosen::Nothing),
        (refused("unavailable"), Chosen::NoDialog),
        (refused("failed"), Chosen::Failed("no".into())),
    ] {
        let heard = understand(&serde_json::from_value(sent.clone()).unwrap());
        assert!(matches!(&heard, Message::News(News::File(chosen)) if *chosen == want), "{sent}");
    }
}
