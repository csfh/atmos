//! The sidebar.

use serde_json::json;

use super::{app, machine, settle, text_size};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};

/// The list of pages is only made again when something in it is another. Whatever happens, it is as in a window that
/// has just been opened.
#[test]
fn the_pages_are_never_out_of_date() {
    fn single(s: &mut AppState, metric: Metric, value: Value) {
        s.metrics
            .put(metric, Reading { state: State::Ok, values: [(String::new(), value)].into(), ..Reading::default() });
    }
    type Change = fn(&mut AppState);
    let changes: [(&str, Change); 9] = [
        ("another page", |s| s.open(Hub::Sound)),
        ("a favorite", |s| s.toggle_favorite(Hub::Sound)),
        ("a problem less", |s| {
            let mut problems = s.metrics.get(Metric::DiagnosticsProblems).clone();
            problems.rows.pop();
            s.metrics.put(Metric::DiagnosticsProblems, problems);
        }),
        ("no problems", |s| {
            s.metrics.put(Metric::DiagnosticsProblems, Reading { state: State::Ok, ..Reading::default() });
        }),
        ("another theme", |s| {
            let colors = [("background", "#fafafa"), ("foreground", "#202020"), ("accent", "#c02040")];
            let rows = colors.map(|(name, value)| json!({"name": name, "value": value}));
            s.metrics
                .put(Metric::AppearanceColors, Reading { state: State::Ok, rows: rows.into(), ..Reading::default() });
        }),
        ("high contrast", |s| single(s, Metric::AccessibilityHighContrast, Value::Flag(true))),
        ("square corners", |s| single(s, Metric::WindowsRounding, Value::Number(0.0))),
        ("larger text", |s| text_size(s, 14.0)),
        ("folded", |s| _ = s.fold_sidebar(false)),
    ];
    let looks = |rt: &rune::Runtime<AppState>| {
        let all = rt.elements().into_iter().filter(|e| e.path.contains("/nav-scroll") && !e.exiting);
        let all = all.map(|e| {
            format!("{} {:?} {:?} {:?} {:?} {:?} {}", e.path, e.label, e.text, e.rect, e.fill, e.text_color, e.radius)
        });
        all.collect::<Vec<_>>()
    };
    let size = (1200.0, 1600.0);
    let mut rt = app(machine(Hub::Home), size);
    let mut before = looks(&rt);
    for (n, (what, change)) in changes.iter().enumerate() {
        change(&mut rt.state);
        rt.invalidate();
        settle(&mut rt);
        let mut fresh = machine(Hub::Home);
        changes[..=n].iter().for_each(|(_, change)| change(&mut fresh));
        let now = looks(&rt);
        assert!(now.len() > 50, "{what}");
        assert_eq!(now, looks(&app(fresh, size)), "{what}");
        // What a favorite is shows only in its menu.
        assert!(*what == "a favorite" || now != before, "{what} changes nothing");
        before = now;
    }
}
