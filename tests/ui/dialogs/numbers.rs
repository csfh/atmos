//! Typing the number of a slider.

use crate::{app, asked, key, machine, press, settle, single, texts, write};
use atmos::metrics::{Metric, State, Value};
use atmos::{AppState, Hub};
use rune::{Key, KeyEvent, Mods, Runtime};
use serde_json::json;

/// Whatever a slider says its value is can be typed for it, so the arrows go on from there.
#[test]
fn a_slider_can_read_what_it_says() {
    use atmos::scale::Scale;
    use atmos::state::typed::read;
    for metric in Metric::ALL.iter().copied().filter(|metric| metric.range().is_some()) {
        let scale = Scale::of(metric);
        let (mut at, mut seen) = (scale.min, 0);
        loop {
            let said = atmos::pages::write(metric, &Value::Number(at));
            let next = scale.stepped(at, 1.0);
            let heard = read(&metric.into(), &said).unwrap_or(f64::NAN);
            assert_eq!(scale.stepped(heard, 1.0), next, "{metric:?} says {said:?} for {at}, and hears {heard}");
            if next == at || seen > 2000 {
                break;
            }
            (at, seen) = (next, seen + 1);
        }
    }
}

/// Where the value of a slider is typed, the arrows take it up and down as they do the slider, from what
/// is typed there. It is set only once it is accepted.
#[test]
fn arrows_step_a_number_that_is_typed() {
    let metric = Metric::WindowsGapsIn;
    let mut rt = app(machine(Hub::Windows), (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    rt.state.metrics.put(metric, single(State::Ok, Value::Number(5.0)));
    rt.state.ask_value(&metric.into(), "Inner gaps");
    rt.invalidate();
    settle(&mut rt);
    let step = |rt: &mut Runtime<AppState>, to: Key, shift, said: &str| {
        rt.key(KeyEvent { key: to, mods: Mods { shift, ..Mods::default() } });
        settle(rt);
        assert_eq!((rt.state.typed("dialog-value"), rt.state.form.fields["dialog-value"].selected()), (said, said));
        assert!(rt.state.metrics.unsent.is_empty());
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
    assert_eq!(asked(&mut rt)["value"], json!(6.0));

    // A name is no number.
    let mut rt = app(machine(Hub::System), (1040.0, 1200.0));
    rt.on_key = Some(atmos::ui::on_key);
    press(&mut rt, "system.hostname button");
    let had = rt.state.typed("dialog-value").to_string();
    key(&mut rt, Key::Up);
    assert_eq!(rt.state.typed("dialog-value"), had);
}

/// A number that is typed another way than the page writes it is still the same. Setting it again would ask for
/// the password for nothing.
#[test]
fn the_same_number_is_not_set_again() {
    for (metric, hub, now, typed, sets) in [
        (Metric::TweaksDirtyRatio, Hub::Tweaks, 20.0, "20", false),
        (Metric::TweaksDirtyRatio, Hub::Tweaks, 20.0, "20,0 %", false),
        (Metric::TweaksFileWatches, Hub::Tweaks, 524_288.0, "524288", false),
        (Metric::IdleLock, Hub::Idle, 600.0, "10", false),
        (Metric::TweaksDirtyRatio, Hub::Tweaks, 20.0, "21", true),
        // The slider has nothing nearer to this, but it isn't the same.
        (Metric::IdleLock, Hub::Idle, 610.0, "10 min", true),
    ] {
        let mut rt = app(machine(hub), (1040.0, 1200.0));
        rt.state.metrics.put(metric, single(State::Ok, Value::Number(now)));
        rt.state.ask_value(&metric.into(), "Value");
        rt.invalidate();
        settle(&mut rt);
        write(&mut rt, typed);
        assert_eq!(rt.state.typed("dialog-value"), typed);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.metrics.unsent.iter().any(|a| a["key"] == metric.name()), sets, "{typed} for {now}");
        assert_eq!(rt.state.overlay.is_some(), sets, "{typed}");
    }
}
