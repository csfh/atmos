use std::rc::Rc;

use super::Scale;
use super::typed::typed;
use crate::metrics::{Action, Metric, Value};
use crate::pages;
use crate::state::{Lever, Own};

#[test]
fn values_are_read_as_people_type_them() {
    use Metric as M;
    for (metric, text, want) in [
        (M::IdleLock, "7", 420.0),
        (M::IdleLock, " 7 min ", 420.0),
        (M::IdleLock, "25m", 1500.0),
        (M::IdleLock, "90 s", 90.0),
        (M::IdleLock, "1 h", 3600.0),
        (M::IdleSuspend, "1 h 20", 4800.0),
        (M::IdleSuspend, "1h 20min", 4800.0),
        (M::IdleSuspend, "1,5 hours", 5400.0),
        (M::IdleLock, "2 min 30", 150.0),
        (M::IdleLock, "Never", 0.0),
        (M::IdleLock, "0", 0.0),
        // Only half minutes can be set.
        (M::IdleLock, "100 s", 90.0),
        (M::AudioVolume, "37", 37.0),
        (M::AudioVolume, "37 %", 37.0),
        (M::WindowsGapsIn, "12PX", 12.0),
        (M::InputSensitivity, "-0,25", -0.25),
        (M::AccessibilityZoom, "1.5x", 1.5),
        (M::AccessibilityZoom, "2×", 2.0),
        (M::WindowsInactiveOpacity, "85%", 0.85),
        (M::WindowsInactiveOpacity, "100", 1.0),
        (M::TweaksFileWatches, "524,288", 524_288.0),
        (M::InputRepeatRate, "40/s", 40.0),
        (M::DisplaysNightLightTemperature, "4000 k", 4000.0),
    ] {
        assert_eq!(typed(&metric.into(), text), Ok(want), "{text}");
    }
    for (metric, text, why) in [
        (M::IdleLock, "soon", "Type a time, such as 7 min or 1 h 20 min"),
        (M::IdleLock, "5 px", "Type a time, such as 7 min or 1 h 20 min"),
        (M::IdleLock, "", "Type a time, such as 7 min or 1 h 20 min"),
        (M::IdleLock, "2 h", "The longest time is 1 h"),
        (M::WindowsGapsIn, "5 min", "Type a number, such as 20 px"),
        (M::WindowsGapsIn, "NaN", "Type a number, such as 20 px"),
        (M::WindowsGapsIn, "41", "The highest value is 40 px"),
        (M::WindowsGapsIn, "-3", "The lowest value is 0 px"),
    ] {
        assert_eq!(typed(&metric.into(), text), Err(why.into()), "{text}");
    }
}

/// What stands beside a slider can be left as it is, or typed again.
#[test]
fn every_value_is_read_as_it_is_written() {
    for &metric in Metric::ALL.iter().filter(|m| m.kind() == crate::metrics::Kind::Level && m.writable()) {
        let scale = Scale::of(metric);
        for place in [0.0, 0.2, 0.5, 0.9, 1.0] {
            let v = scale.at(place);
            let said = pages::write(metric, &Value::Number(v));
            let read = typed(&metric.into(), &said).unwrap_or_else(|e| panic!("{metric:?} {said}: {e}"));
            assert!((read - v).abs() < 1e-6, "{metric:?} {said}: {read} for {v}");
        }
    }
}

#[test]
fn times_are_spread_by_what_is_chosen() {
    let hour = Scale::new(0.0, 3600.0, 30.0, true);
    for i in 0..hour.stops.len() {
        let (stop, place) = (hour.stops[i], i as f64 / (hour.stops.len() - 1) as f64);
        assert!((hour.place(stop) - place).abs() < 1e-9 && hour.at(place) == stop, "{stop}");
    }
    assert_eq!((hour.at(0.0), hour.at(1.0)), (0.0, 3600.0));
    assert!(hour.place(300.0) > 0.5, "five minutes are more than halfway");
    // One that was set elsewhere is between its neighbors, and the keys go to them.
    assert!(hour.place(300.0) < hour.place(420.0) && hour.place(420.0) < hour.place(600.0));
    assert_eq!((hour.stepped(420.0, 1.0), hour.stepped(420.0, -1.0)), (600.0, 300.0));
    assert_eq!((hour.stepped(300.0, 2.0), hour.stepped(3600.0, 1.0), hour.stepped(30.0, -5.0)), (900.0, 3600.0, 0.0));
    // Only what atmosd takes.
    let whole = Scale::new(0.0, 7200.0, 60.0, true);
    assert!(whole.stops.iter().all(|stop| stop % 60.0 == 0.0) && whole.stops.last() == Some(&7200.0));
}

#[test]
fn others_are_even() {
    let scale = Scale::new(-1.0, 1.0, 0.1, false);
    assert_eq!((scale.place(0.0), scale.at(0.5), scale.at(0.649)), (0.5, 0.0, 0.3));
    assert_eq!((scale.stepped(0.2, 1.0), scale.stepped(1.0, 1.0), scale.stepped(0.0, -3.0)), (0.3, 1.0, -0.3));
    assert_eq!(scale.place(5.0), 1.0);
}

/// How far such a slider goes and what stands after its number is only known from the device.
#[test]
fn a_control_of_a_device_has_a_scale_of_its_own() {
    let lever = |range, unit: &str| Lever {
        own: Some(Rc::new(Own { range, unit: unit.into(), name: "Zoom".into(), set: Action::CameraSet })),
        ..Lever::of(Metric::CameraControls, "brio zoom")
    };
    let (turn, time) = (lever((-10.0, 10.0, 1.0), "°"), lever((0.3, 204.7, 0.1), " ms"));
    for (lever, text, want) in [
        (&turn, "-3°", Ok(-3.0)),
        (&turn, "4.4", Ok(4.0)),
        (&turn, "11", Err("The highest value is 10°")),
        (&time, "25 ms", Ok(25.0)),
        (&time, "0,5", Ok(0.5)),
        (&time, "long", Err("Type a number, such as 102.5 ms")),
    ] {
        assert_eq!(typed(lever, text), want.map_err(String::from), "{text}");
    }
    assert_eq!((turn.write(-0.0), time.write(0.1 + 0.2)), ("0°".into(), "0.3 ms".into()));
    let call = time.call(0.1 + 0.2);
    assert_eq!((call.key(), call.args[1].1.as_str()), ("camera.set brio zoom".into(), Some("0.3")));
}
