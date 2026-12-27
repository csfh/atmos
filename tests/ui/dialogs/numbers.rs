//! Typing the number of a slider.

use crate::{Atmosd, app, asked, key, machine, press, settle, slider, texts, value, write};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Where the value of a slider is typed, the arrows take it up and down as they do the slider, from what
/// is typed there. It is set only once it is accepted.
#[test]
fn arrows_step_a_number_that_is_typed() {
    let metric = "windows.gaps_in";
    let mut rt = app(machine(Hub::Windows), (1040.0, 1200.0));
    rt.state.feed.put(metric, value(5.0));
    rt.state.ask_value(&slider(&rt.state, metric));
    rt.invalidate();
    settle(&mut rt);
    let step = |rt: &mut Runtime<AppState>, to: Key, shift, said: &str| {
        rt.key(KeyEvent { key: to, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
        assert_eq!((rt.state.typed("dialog-value"), rt.state.form.fields["dialog-value"].selected()), (said, said));
        assert!(rt.state.feed.requests().is_empty());
    };
    step(&mut rt, Key::Up, false, "6 px");
    step(&mut rt, Key::Down, false, "5 px");
    step(&mut rt, Key::Up, true, "15 px");
    step(&mut rt, Key::PageDown, false, "5 px");
    step(&mut rt, Key::PageDown, false, "0 px");
    // Typing goes on from there, and so do they from what was typed. What was wrong with it is over.
    write(&mut rt, "999");
    key(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(texts(&rt).contains(&"The highest value is 40 px.".to_string()));
    step(&mut rt, Key::Down, false, "40 px");
    assert!(!texts(&rt).contains(&"The highest value is 40 px.".to_string()));
    write(&mut rt, "twelve");
    step(&mut rt, Key::Up, false, "6 px");
    key(&mut rt, Key::Enter);
    assert_eq!(asked(&rt)["value"], json!(6.0));

    // A name is no number.
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    press(&mut rt, "system.hostname button 0");
    let had = rt.state.typed("dialog-value").to_string();
    key(&mut rt, Key::Up);
    assert_eq!(rt.state.typed("dialog-value"), had);
}

/// A number that is typed another way than the page writes it is still the same. Setting it again would ask for
/// the password for nothing.
#[test]
fn the_same_number_is_not_set_again() {
    for (metric, hub, now, typed, sets) in [
        ("tweaks.dirty_ratio", Hub::Tweaks, 20.0, "20", false),
        ("tweaks.dirty_ratio", Hub::Tweaks, 20.0, "20,0 %", false),
        ("tweaks.file_watches", Hub::Tweaks, 524_288.0, "524288", false),
        ("idle.lock", Hub::Idle, 600.0, "10", false),
        ("tweaks.dirty_ratio", Hub::Tweaks, 20.0, "21", true),
        // The slider has nothing nearer to this, but it isn't the same.
        ("idle.lock", Hub::Idle, 610.0, "10 min", true),
    ] {
        let mut rt = app(machine(hub), (1040.0, 1200.0));
        rt.state.feed.put(metric, value(now));
        rt.state.ask_value(&slider(&rt.state, metric));
        rt.invalidate();
        settle(&mut rt);
        write(&mut rt, typed);
        assert_eq!(rt.state.typed("dialog-value"), typed);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.feed.requests().iter().any(|a| a["key"] == metric), sets, "{typed} for {now}");
        assert_eq!(rt.state.overlay.is_some(), sets, "{typed}");
    }
}
