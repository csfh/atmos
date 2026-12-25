use super::{Inner, News};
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
