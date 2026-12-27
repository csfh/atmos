//! What a test does with the window, and what comes of what the window asked for.

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value as Json, json};

use atmos::feed::{Chosen, Lost, News};
use atmos::theme::FAMILIES;
use atmos::{AppState, view};

use crate::standin::{Atmosd, Done, Refused};

thread_local! {
    /// The fonts of the window, for this test only: others run at the same time, and Rune measures for all of them with
    /// those of the last. Without an atmosd that hands one over, the font for code is the one that Rune finds.
    static FONTS: String = {
        let code = format!("ui-monospace, {}", FAMILIES.1);
        std::mem::forget(rune::text::with_families(FAMILIES.0, &code));
        code
    };
}

/// A window as the running one is, once nothing moves in it any more.
pub fn app(mut state: AppState, size: (f32, f32)) -> Runtime<AppState> {
    // The pointer comes from the corner to where a test first moves it.
    state.still.pointer_at.get_or_insert((0.0, 0.0));
    let code = FONTS.with(String::clone);
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    rt.set_font_families(FAMILIES.0, &code);
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    settle(&mut rt);
    rt
}

pub fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

/// Presses what has this key, or of "a row › Remove" the "Remove" in the menu of that row.
#[track_caller]
pub fn press(rt: &mut Runtime<AppState>, key: &str) {
    if let Some((row, does)) = key.split_once(" › ") {
        press(rt, &format!("{row} more"));
        let offers = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/") && e.role == "menuitem");
        let offer = offers.filter(|e| e.label.as_deref() == Some(does)).find_map(|e| e.key);
        return press(rt, &offer.unwrap_or_else(|| panic!("no {key}")));
    }
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    press_at(rt, x, y);
}

/// Presses with the pointer at this place, and lets the window settle.
#[track_caller]
pub fn press_at(rt: &mut Runtime<AppState>, x: f32, y: f32) {
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(rt);
}

pub fn key(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
}

/// Has the field of the open dialog hold this instead, as if it was typed.
pub fn retype(rt: &mut Runtime<AppState>, field: &str, text: &str) {
    rt.state.field(field).text = text.into();
    rt.state.reconsider();
    settle(rt);
}

pub fn write(rt: &mut Runtime<AppState>, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.into()));
    }
    settle(rt);
}

/// What the last press asked atmosd for, without the request's number.
#[track_caller]
pub fn asked(rt: &Runtime<AppState>) -> Json {
    let mut last = rt.state.feed.requests().pop().expect("nothing was asked for");
    assert!(rt.state.feed.requests().is_empty(), "more was asked for");
    last.as_object_mut().unwrap().remove("id");
    last
}

/// This comes of the dialog for a file or a folder that the last press asked atmosd for. Gives what dialog that was.
#[track_caller]
pub fn choose(rt: &mut Runtime<AppState>, chosen: Chosen) -> Json {
    let mut asked = asked(rt);
    assert_eq!(asked["op"], "files.choose");
    rt.state.feed.hear(News::File(chosen));
    settle(rt);
    let mut file = asked["value"].take();
    file.as_object_mut().unwrap().retain(|name, of| name != "into" && *of != json!("") && *of != json!([]));
    file
}

/// The desktop has no dialog for files, so the path that the last press asked for has to be typed.
#[track_caller]
pub fn has_no_dialog(rt: &mut Runtime<AppState>) {
    let file = rt.state.feed.requests().last().expect("no file was asked for")["value"].clone();
    let asks = rt.state.feed.by_path(&file);
    choose(rt, Chosen::Typed(asks));
}

/// Somebody chooses this path.
#[track_caller]
pub fn choose_path(rt: &mut Runtime<AppState>, path: &str) -> Json {
    choose(rt, Chosen::Path(path.into()))
}

/// Goes on with Tab until this is so. It gives up after more tabs than any page needs, which the test then sees.
pub fn tab_until(rt: &mut Runtime<AppState>, done: impl Fn(&Runtime<AppState>) -> bool) {
    for _ in 0..900 {
        if done(rt) {
            break;
        }
        key(rt, Key::Tab);
    }
}

/// The window loses atmosd, and says so.
pub fn disconnect(rt: &mut Runtime<AppState>) {
    rt.state.feed.lose(Lost::Stopped);
    // A restart is shorter than what is told of.
    rt.state.gone = Some((0.0, true));
    settle(rt);
}

/// Answers the request with this id, and lets the window show what came of it.
#[track_caller]
pub fn answer(rt: &mut Runtime<AppState>, id: u32, how: Result<Done, Refused>) {
    rt.state.feed.answer(id, how);
    settle(rt);
}

/// Has atmosd do what the last press asked for.
#[track_caller]
pub fn grant(rt: &mut Runtime<AppState>) {
    settle(rt);
    let last = rt.state.feed.requests().pop().expect("nothing was asked for");
    answer(rt, last["id"].as_u64().unwrap() as u32, Ok(Done::default()));
}

/// Presses what puts a list in another order, which atmosd does.
#[track_caller]
pub fn sort(rt: &mut Runtime<AppState>, list: &str, by: &str) {
    press(rt, &format!("{list} order-{by}"));
    grant(rt);
}

/// Has a long list show all of its rows.
pub fn show_all(s: &mut AppState, list: &str) {
    s.long.shown.insert(list.into(), usize::MAX);
}

/// The frames drawn until nothing moves.
pub fn frames(rt: &mut Runtime<AppState>) -> usize {
    (0..120).take_while(|_| rt.frame(1.0 / 60.0)).count()
}
