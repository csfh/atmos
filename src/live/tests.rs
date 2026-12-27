use rune::{Env, Runtime};
use serde_json::json;

use super::poll;
use crate::Hub;
use crate::metrics::{Metric, Reading, State};
use crate::state::AppState;

/// What had a placeholder is there as soon as it is read, and so is a row that wasn't there before.
#[test]
fn what_is_read_does_not_fade_in() {
    for frames in [1, 8, 30] {
        let state = AppState { active_hub: Hub::Displays, ..AppState::default() };
        let mut rt = Runtime::new(state, crate::view, (1040.0, 900.0), Env::new(true, 1.0));
        rt.poll = Some(poll);
        // An app that has been open for a while opens the page.
        rt.state.open(Hub::Sound);
        rt.invalidate();
        (0..60).for_each(|_| {
            rt.frame(1.0 / 60.0);
        });
        rt.state.open(Hub::Displays);
        rt.invalidate();
        (0..frames).for_each(|_| {
            rt.frame(1.0 / 60.0);
        });
        let display = |name: &str, title: &str| {
            json!({
                "name": name, "title": title, "called": title, "on": true, "mode": "1x1@60", "modes": [], "resolutions": [],
                "rates": [], "scale": 1, "scales": [], "rotation": "0", "rotations": [], "focused": true, "x": 0, "y": 0, "width": 1, "height": 1,
            })
        };
        let arrive = |rt: &mut Runtime<AppState>, rows: Vec<serde_json::Value>| {
            let reading = Reading { state: State::Ok, at: 1, rows, ..Reading::default() };
            rt.state.metrics.arrives(Metric::DisplaysConnected, reading);
            rt.frame(1.0 / 60.0);
            rt.frame(1.0 / 60.0);
        };
        let seen = |rt: &Runtime<AppState>, title: &str| {
            let all = rt.elements();
            let of = all.iter().filter(|e| e.text.as_deref() == Some(title) && e.path.ends_with(" label"));
            of.map(|e| e.opacity).next().unwrap_or_else(|| panic!("no {title}"))
        };
        let (first, second) = (display("eDP-1", "Built-in display"), display("DP-1", "Dell"));
        // The list is made of this, too, and waits for both.
        rt.state.metrics.put(Metric::DisplaysLight, Reading { state: State::Ok, ..Reading::default() });
        arrive(&mut rt, vec![first.clone()]);
        assert!(seen(&rt, "Built-in display") > 0.99, "after {frames} frames");
        (0..30).for_each(|_| {
            rt.frame(1.0 / 60.0);
        });
        arrive(&mut rt, vec![first, second]);
        assert!(seen(&rt, "Built-in display") > 0.99);
        // Rows make room for a new one at once, so it is there at once too.
        assert!(seen(&rt, "Dell") > 0.99, "after {frames} frames");
    }
}
