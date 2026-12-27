//! What somebody types for the value of a slider.

use super::Lever;
use crate::metrics::Unit;

/// That of a control of a device is only something to write after its number.
fn unit(lever: &Lever) -> Option<Unit> {
    lever.metric.unit().filter(|_| lever.own.is_none())
}

/// What somebody typed for a value of a slider, whether it can have that or not. A time without a unit
/// is in minutes.
pub fn read(lever: &Lever, text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let unit = unit(lever);
    let value = match unit {
        Some(Unit::Seconds) => time(&text),
        _ => {
            // Its own unit may be there, as it is written on the page.
            let own = lever
                .write(lever.scale().max)
                .to_lowercase()
                .trim_start_matches(|c: char| !c.is_alphabetic() && !"%×/°".contains(c))
                .to_string();
            let number = text.strip_suffix(own.as_str()).unwrap_or(&text);
            let number = if own == "×" { number.trim_end_matches('x') } else { number };
            // Counts have their digits in threes. Elsewhere a comma is what many have for a point.
            let comma = if unit == Some(Unit::Count) { "" } else { "." };
            let number = number.trim().replace(',', comma).replace('−', "-").parse::<f64>().ok();
            // It is told in percent, and is a part.
            number.map(|v| if unit == Some(Unit::Factor) && own == "%" { v / 100.0 } else { v })
        }
    };
    value.filter(|v| v.is_finite())
}

/// [`read`], as the nearest value that the slider can have. Otherwise what to type instead.
pub fn typed(lever: &Lever, text: &str) -> Result<f64, String> {
    let (scale, unit) = (lever.scale(), unit(lever));
    let write = |v: f64| lever.write(v);
    let Some(value) = read(lever, text) else {
        return Err(match unit == Some(Unit::Seconds) {
            true => "Type a time, such as 7 min or 1 h 20 min".into(),
            false => format!("Type a number, such as {}", write(scale.at(0.5))),
        });
    };
    // Not what is off by the last digit of what the page says.
    if value < scale.min - scale.step / 2.0 {
        return Err(format!("The lowest value is {}", write(scale.min)));
    }
    if value > scale.max + scale.step / 2.0 {
        let most = if unit == Some(Unit::Seconds) { "longest time" } else { "highest value" };
        return Err(format!("The {most} is {}", write(scale.max)));
    }
    Ok(scale.snap(value))
}

/// What can be typed for a value of a slider.
pub fn range(lever: &Lever) -> String {
    let scale = lever.scale();
    let write = |v: f64| lever.write(v);
    match unit(lever) {
        Some(Unit::Seconds) if scale.min == 0.0 => {
            format!("Type a time up to {}, or 0 for never", write(scale.max))
        }
        _ => format!("Type a value from {} to {}", write(scale.min), write(scale.max)),
    }
}

/// "7", "7 min", "90 s", "1 h 20" or "1.5 h" in seconds.
fn time(text: &str) -> Option<f64> {
    if matches!(text, "never" | "off") {
        return Some(0.0);
    }
    let text = text.replace(',', ".");
    let (mut rest, mut seconds, mut unit) = (text.trim(), None, 3600.0);
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let (number, after) = rest.split_at(end);
        let after = after.trim_start();
        let (word, after) = after.split_at(after.find(|c: char| !c.is_alphabetic()).unwrap_or(after.len()));
        unit = match word {
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            // The rest of an hour, or of a minute.
            "" => unit / 60.0,
            _ => return None,
        };
        seconds = Some(seconds.unwrap_or(0.0) + number.parse::<f64>().ok()? * unit);
        rest = after.trim_start();
    }
    seconds
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::typed;
    use crate::metrics::{Action, Metric, Value};
    use crate::pages;
    use crate::scale::Scale;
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
}
