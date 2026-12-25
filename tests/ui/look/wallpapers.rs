//! Wallpapers.

use crate::{app, asked, key, machine, press, reading, rect_of, settle, single, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, Runtime};
use serde_json::json;

/// Wallpapers are chosen by their looks, one without a preview by its name. The one in use is among
/// the first, and the rest are a press away.
#[test]
fn wallpapers_are_chosen_by_their_picture() {
    let row =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": false});
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceWallpapers, Reading { rows: (0..10).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text("/w/8.jpg".into())));
    let mut rt = app(s, (1040.0, 2000.0));
    let names = |rt: &Runtime<AppState>| texts(rt).into_iter().filter(|t| t.starts_with("Number")).collect::<Vec<_>>();
    assert_eq!(names(&rt), ["Number 8", "Number 0", "Number 1", "Number 2", "Number 3", "Number 4"]);
    press(&mut rt, "wallpapers more");
    settle(&mut rt);
    assert_eq!(names(&rt), (0..10).map(|i| format!("Number {i}")).collect::<Vec<_>>());

    let card = |rt: &Runtime<AppState>| rect_of(rt, "/wallpaper-∕w∕2.jpg");
    let before = card(&rt);
    press(&mut rt, "wallpaper-∕w∕2.jpg");
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.wallpaper", "value": "/w/2.jpg"}));
    assert!(texts(&rt).contains(&"Applying…".into()));
    rt.state.metrics.answer(1_000_001, Err("File does not exist: /w/2.jpg".into()));
    rt.invalidate();
    settle(&mut rt);
    let told: Vec<_> =
        rt.elements().into_iter().filter(|e| e.text.as_deref().is_some_and(|t| t.contains("not exist"))).collect();
    assert!(told.len() == 1 && told[0].path.contains("2.jpg/"), "{told:?}");
    assert_eq!(card(&rt), before);

    // Where to put one's own is told in full in the narrowest window.
    let rt = app(machine(Hub::Appearance), (480.0, 2000.0));
    let (hint, page) = (rect_of(&rt, "/where/hint"), rect_of(&rt, "/wallpapers-block"));
    assert!(hint[0] + hint[2] <= page[0] + page[2] + 0.5 && hint[3] > 20.0, "{hint:?} in {page:?}");
}

/// A picture of one's own becomes the wallpaper, also one that a camera has named in capitals.
#[test]
fn a_wallpaper_can_be_added() {
    let mut rt = app(machine(Hub::Appearance), (1040.0, 1400.0));
    press(&mut rt, "appearance.add_wallpaper button");
    let kinds = rt.file_dialog().expect("it asks for a file").1.filters[0].1.clone();
    assert!(["jpg", "JPG", "webm"].iter().all(|kind| kinds.iter().any(|k| k == kind)), "{kinds:?}");
    // Nothing happens without one.
    rt.resolve_file_dialog(None).unwrap();
    settle(&mut rt);
    assert!(rt.state.metrics.attempt(Metric::AppearanceWallpaper).is_none());
    press(&mut rt, "appearance.add_wallpaper button");
    rt.resolve_file_dialog(Some("/data/IMG_1.JPG".into())).unwrap();
    settle(&mut rt);
    let want = json!({"op": "actions.run", "key": "appearance.add_wallpaper", "value": {"file": "/data/IMG_1.JPG"}});
    assert_eq!(asked(&mut rt), want);
}

/// What was added can be removed, which asks first. What came with the theme can't.
#[test]
fn an_added_wallpaper_can_be_removed() {
    let row =
        |i: usize| json!({"file": format!("/w/{i}.jpg"), "name": format!("Number {i}"), "preview": "", "own": i > 1});
    let mut s = machine(Hub::Appearance);
    s.metrics.put(Metric::AppearanceWallpapers, Reading { rows: (0..4).map(row).collect(), ..reading(State::Ok, []) });
    s.metrics.put(Metric::AppearanceWallpaper, single(State::Ok, Value::Text("/w/3.jpg".into())));
    let mut rt = app(s, (1040.0, 1400.0));
    let of = |i: usize| format!("wallpaper-∕w∕{i}.jpg remove");
    assert_eq!((0..4).map(|i| rt.find(&of(i)).is_some()).collect::<Vec<_>>(), [false, false, true, true]);
    let height = |rt: &Runtime<AppState>, i: usize| rect_of(rt, &format!("/wallpaper-∕w∕{i}.jpg"))[3];
    let first = height(&rt, 0);
    assert!((1..4).all(|i| height(&rt, i) == first), "a card is higher than another");
    let name = |i: usize| rect_of(&rt, &format!("/wallpaper-∕w∕{i}.jpg name"))[1];
    assert_eq!(name(1), name(2), "their names are in line");

    // The arrow keys come by it, and it is pressed as any button.
    press(&mut rt, "wallpaper-∕w∕3.jpg");
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Enter);
    assert!(texts(&rt).iter().any(|t| t.contains("another wallpaper is shown")), "{:?}", texts(&rt));
    key(&mut rt, Key::Escape);
    press(&mut rt, &of(2));
    assert!(texts(&rt).contains(&"Remove the wallpaper Number 2?".into()));
    assert!(texts(&rt).contains(&"The file is moved to the trash.".into()));
    press(&mut rt, "dialog-accept");
    let want = json!({"op": "actions.run", "key": "appearance.remove_wallpaper", "value": {"file": "/w/2.jpg"}});
    assert_eq!(asked(&mut rt), want);
    assert!(texts(&rt).contains(&"Removing…".into()));
    assert_eq!(height(&rt, 2), first);
    rt.state.metrics.answer(1_000_001, Err("the wallpaper is still in use, so it wasn't removed".into()));
    rt.invalidate();
    settle(&mut rt);
    assert!(texts(&rt).iter().any(|t| t.contains("still in use")));
    assert_eq!(height(&rt, 2), first);
}

/// The file of a wallpaper may be deleted while it is shown. Another can still be picked.
#[test]
fn a_wallpaper_that_is_gone_leaves_the_others() {
    let mut s = machine(Hub::Appearance);
    let gone = Reading { reason: Some("the current wallpaper is missing".into()), ..reading(State::Unavailable, []) };
    s.metrics.put(Metric::AppearanceWallpaper, gone);
    let first = s.metrics.get(Metric::AppearanceWallpapers).rows[0]["file"].as_str().unwrap().to_string();
    let mut rt = app(s, (560.0, 1600.0));
    assert!(texts(&rt).contains(&"The current wallpaper is missing.".into()), "{:?}", texts(&rt));
    press(&mut rt, &format!("wallpaper-{}", first.replace('/', "∕")));
    assert_eq!(asked(&mut rt), json!({"op": "metrics.set", "key": "appearance.wallpaper", "value": first}));
}
