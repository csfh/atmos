use serde_json::json;

use super::messages::{Message, understand};
use super::{Chosen, Inner, Lost, News};
use atmos_protocol::view::{Frame, Update};

/// Of a page each says something else. Of all other news only the latest counts.
#[test]
fn uncollected_news_does_not_pile_up() {
    let mut inner = Inner::default();
    let frame = |undo: String| News::Frame(Frame { undo, ..Frame::default() }.into());
    for n in 0..5000 {
        inner.push(frame(n.to_string()));
        inner.push(News::Charts(Vec::new()));
        inner.push(News::Connected);
        inner.push(News::Lost(Lost::Stopped));
    }
    assert_eq!(inner.news.len(), 3);
    assert!(matches!(inner.news.last(), Some(News::Lost(Lost::Stopped))));

    inner.push(News::Page(Update::default()));
    inner.push(News::Page(Update::default()));
    inner.push(frame("the last".into()));
    assert_eq!(inner.news.len(), 5);
    assert!(matches!(inner.news.last(), Some(News::Frame(frame)) if frame.undo == "the last"));
}

/// Whoever closed the dialog is told nothing, and what can't be used says why. Only without a dialog is a path typed.
#[test]
fn an_answer_tells_what_came_of_a_dialog() {
    let refused = |code: &str| json!({"id": 8, "ok": false, "error": {"code": code, "message": "no", "says": "No."}});
    let hears = |sent: serde_json::Value| match understand(&serde_json::from_value(sent).unwrap()) {
        Message::News(News::File(chosen)) => chosen,
        _ => panic!("it is about something else"),
    };
    assert_eq!(hears(json!({"id": 8, "ok": true, "result": {"path": "/a b"}})), Chosen::Path("/a b".into()));
    assert_eq!(hears(refused("dismissed")), Chosen::Nothing);
    assert_eq!(hears(refused("failed")), Chosen::Failed("No.".into()));
    let asks = json!({"title": "Open a file", "button": "Open"});
    let Chosen::Typed(dialog) = hears(json!({"id": 8, "ok": true, "result": {"asks": asks}})) else {
        panic!("there is nothing to type in")
    };
    assert_eq!(dialog.title, "Open a file");
}
