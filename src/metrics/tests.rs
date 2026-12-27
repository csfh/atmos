use std::collections::BTreeMap;

use super::feed::Feed;
use super::link::{Done, JOBS, Link, News};
use super::{Action, BluetoothDevicesRow, Call, Chart, History, Metric, Reading, State, Value};

/// atmosd first says of everything that it is still reading it. After it was started again a page would be
/// empty for that long.
#[test]
fn what_was_read_stays_until_it_is_read_again() {
    const METRIC: Metric = Metric::InputSensitivity;
    let mut feed = Feed::default();
    feed.watch(&[METRIC]);
    let arrives = |feed: &mut Feed, state: State, value: Option<f64>| {
        let values = value.into_iter().map(|v| (String::new(), Value::Number(v))).collect();
        feed.arrives(METRIC, Reading { state, values, ..Reading::default() });
        (feed.receive(), feed.number(METRIC), feed.awaits(METRIC))
    };
    assert_eq!(arrives(&mut feed, State::Pending, None), (false, None, true));
    assert_eq!(arrives(&mut feed, State::Ok, Some(0.5)), (true, Some(0.5), false));
    feed.lose(Some("the Atmos service stopped"));
    feed.lose(None);
    assert_eq!(arrives(&mut feed, State::Pending, None), (true, Some(0.5), true));
    assert_eq!(arrives(&mut feed, State::Pending, None), (false, Some(0.5), true));
    assert_eq!(arrives(&mut feed, State::Ok, Some(0.25)), (true, Some(0.25), false));
}

/// While audio is started again there are no speakers for a moment. The page doesn't lose their settings for
/// that, and says so afterwards if they are still missing.
#[test]
fn sound_stays_while_it_is_started_again() {
    const METRIC: Metric = Metric::AudioVolume;
    let mut feed = Feed::default();
    feed.watch(&[METRIC]);
    let arrives = |feed: &mut Feed, state: State, value: Option<f64>| {
        let values = value.into_iter().map(|v| (String::new(), Value::Number(v))).collect();
        feed.arrives(METRIC, Reading { state, values, ..Reading::default() });
        (feed.receive(), feed.number(METRIC), feed.get(METRIC).state)
    };
    feed.run(&Call::new(Action::AudioRestart));
    assert_eq!(arrives(&mut feed, State::Ok, Some(80.0)).1, Some(80.0), "nothing was there before");
    for (job, last, after) in [(2, Some(80.0), State::Ok), (3, None, State::Unavailable)] {
        feed.link = None;
        feed.run(&Call::new(Action::AudioRestart));
        assert_eq!(arrives(&mut feed, State::Unavailable, None), (false, Some(80.0), State::Ok));
        assert_eq!(arrives(&mut feed, after, last), (false, Some(80.0), State::Ok));
        feed.link = None;
        (1..=job).for_each(|id| feed.answer(JOBS + id, Ok(Done::default())));
        assert_eq!((feed.receive(), feed.number(METRIC), feed.get(METRIC).state), (last.is_none(), last, after));
    }
}

/// Until every chart of another time span is there, all of them show the one before.
#[test]
fn the_charts_go_over_to_another_time_span_together() {
    const HOUR: i64 = 3_600_000;
    let charts = |span_ms| [Metric::CpuUsage, Metric::SystemLoad].map(|metric| Chart { metric, span_ms, points: 9 });
    let mut feed = Feed::default();
    let arrives = |feed: &mut Feed, metric, span: Result<i64, &str>| {
        let history = span.map(|to| History { from: 0, to, step_ms: 1, points: BTreeMap::new() });
        feed.link = Some(Link::told(vec![News::History(metric, history.map_err(String::from))]));
        let changed = feed.receive();
        let shown = [Metric::CpuUsage, Metric::SystemLoad]
            .map(|metric| feed.history(metric).map(|found| found.map(|h| h.to / HOUR).unwrap_or(-1)));
        (changed, shown)
    };
    // What isn't there yet is shown as it comes.
    feed.follow_charts(&charts(24 * HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (true, [Some(24), None]));
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Ok(24 * HOUR)), (true, [Some(24), Some(24)]));
    feed.follow_charts(&charts(HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Ok(HOUR)), (false, [Some(24), Some(24)]));
    // Late, and about a time span that nobody looks at any more.
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (false, [Some(24), Some(24)]));
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(HOUR)), (true, [Some(1), Some(1)]));
    // One that can't be read is there too. Half of a time span that was left again is forgotten.
    feed.follow_charts(&charts(24 * HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Err("no")), (false, [Some(1), Some(1)]));
    feed.follow_charts(&charts(HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(HOUR)), (true, [Some(1), Some(1)]));
    feed.follow_charts(&charts(24 * HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (false, [Some(1), Some(1)]));
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Err("no")), (true, [Some(24), Some(-1)]));
}

#[test]
fn a_reading_has_the_type_atmosd_sent() {
    let read = |json: &str| serde_json::from_str::<Reading>(json).unwrap();
    let on = read(r#"{"name":"a","state":"ok","at":1,"values":{"":true}}"#);
    assert_eq!((on.flag(), on.number()), (Some(true), None));
    assert_eq!(Metric::BluetoothPowered.format(on.value().unwrap()), "On");
    let volume = read(r#"{"name":"a","state":"ok","at":1,"values":{"":65}}"#);
    assert_eq!(Metric::AudioVolume.format(volume.value().unwrap()), "65%");

    let mut feed = Feed::default();
    assert!(feed.table::<BluetoothDevicesRow>().is_empty());
    let rows = r#"{"state":"ok","at":1,"rows":[{"address":"1","name":"Headset","kind":"Headset","connected":true,"battery":80},
        {"address":"2","name":"Mouse","kind":"Mouse","connected":false}]}"#;
    feed.put(Metric::BluetoothDevices, read(rows));
    let rows = feed.table::<BluetoothDevicesRow>();
    assert_eq!((rows[0].battery, rows[1].battery, rows[1].name.as_str()), (Some(80.0), None, "Mouse"));
}
