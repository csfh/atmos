//! What a test sees and hears of the window.

use rune::{ElementInfo, Runtime};
use serde_json::{Value as Json, json};

use atmos_protocol::view::{Entry, Kind, Slide, Swatches};

use atmos::AppState;
use atmos::feed::Drawn;

/// A text without what only decides how it is drawn.
pub fn plain(text: &str) -> String {
    text.replace('\u{a0}', " ").replace(['\u{202f}', '\u{2060}'], "")
}

pub fn texts(rt: &Runtime<AppState>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).map(|text| plain(&text)).collect()
}

pub fn placeholders(rt: &Runtime<AppState>) -> usize {
    rt.elements().iter().filter(|e| e.label.as_deref() == Some("Reading")).count()
}

#[track_caller]
pub fn rect_of(rt: &Runtime<AppState>, end: &str) -> [f32; 4] {
    rt.elements().into_iter().find(|e| e.path.ends_with(end)).unwrap_or_else(|| panic!("no {end}")).rect
}

/// The first element whose path ends with `end`, if there is one.
pub fn ending(rt: &Runtime<AppState>, end: &str) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.path.ends_with(end))
}

/// The element that has the keyboard, if one does.
pub fn focused(rt: &Runtime<AppState>) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.focused)
}

/// Whether the window says this text, as a whole.
pub fn says(rt: &Runtime<AppState>, text: &str) -> bool {
    texts(rt).iter().any(|t| t == text)
}

/// The rows of a list of the open page, as atmosd has them.
#[track_caller]
pub fn rows_of(s: &AppState, list: &str) -> Vec<Entry> {
    let page = s.feed.page().expect("nothing is known of the page");
    page.item(list).unwrap_or_else(|| panic!("no {list}")).rows.clone()
}

/// The metrics that the open page has charts of.
pub fn charts_of(s: &AppState) -> Vec<String> {
    let charts = s.feed.page().unwrap().items().filter(|item| item.kind == Kind::Chart);
    charts.map(|item| item.metric.clone()).collect()
}

/// What the control of a setting shows, which may be only asked for yet.
#[track_caller]
pub fn showing(s: &AppState, setting: &str) -> Json {
    let page = s.feed.page().unwrap();
    let drawn = page.items().find(|item| item.drawn.keys().contains(&setting)).map(|item| &item.drawn);
    if let Some(Drawn::Accents(Swatches { pick: Some(pick), .. })) = drawn {
        return json!(s.feed.picked(pick));
    }
    let item = page.item(setting).unwrap_or_else(|| panic!("no {setting}"));
    match (&item.switch, &item.slide, &item.pick) {
        (Some(switch), ..) => json!(s.feed.flipped(switch).0),
        (_, Some(slide), _) => json!(s.feed.level(slide)),
        (.., Some(pick)) => json!(s.feed.picked(pick)),
        _ => json!(item.value),
    }
}

/// The slider of a setting on the open page.
#[track_caller]
pub fn slider(s: &AppState, setting: &str) -> Slide {
    let item = s.feed.page().unwrap().item(setting);
    item.and_then(|item| item.slide.clone()).unwrap_or_else(|| panic!("{setting} has no slider"))
}

/// The least and the most that a slider goes to, and how far apart its values are.
#[track_caller]
pub fn range(s: &AppState, setting: &str) -> (f64, f64, f64) {
    let scale = slider(s, setting).scale;
    (scale.min, scale.max, scale.step)
}

/// The key of the element that has the keyboard, if it has one.
pub fn focused_key(rt: &Runtime<AppState>) -> Option<String> {
    focused(rt).and_then(|e| e.key)
}

/// What a screen reader is given: every node with whether changes to it are announced, which goes
/// for all that is inside an announced one, too.
pub fn spoken(rt: &Runtime<AppState>) -> Vec<(Json, bool)> {
    fn gather(node: &Json, live: bool, all: &mut Vec<(Json, bool)>) {
        let states = node["states"].as_array().into_iter().flatten().filter_map(Json::as_str);
        let live = live || states.into_iter().any(|state| state.starts_with("live-"));
        all.push((node.clone(), live));
        for child in node["children"].as_array().into_iter().flatten() {
            gather(child, live, all);
        }
    }
    let mut all = Vec::new();
    gather(&rt.accessibility_json(), false, &mut all);
    all
}

/// The names that are announced.
pub fn announced(rt: &Runtime<AppState>) -> Vec<String> {
    let live = spoken(rt).into_iter().filter(|(_, live)| *live);
    live.filter_map(|(node, _)| Some(node["name"].as_str()?.to_string())).filter(|name| !name.is_empty()).collect()
}
