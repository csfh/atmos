//! Where the values of a slider are along it.

use crate::metrics::{Metric, Unit, Value};
use crate::pages;

/// Times to choose from, in seconds, each as far along as the next. Evenly spread over hours, the
/// few minutes that most want would be next to nothing.
const TIMES: [f64; 17] = [
    0.0, 30.0, 60.0, 90.0, 120.0, 150.0, 180.0, 240.0, 300.0, 600.0, 900.0, 1200.0, 1800.0, 2700.0, 3600.0, 5400.0,
    7200.0,
];

/// See [`Scale::usual`]. Those of the kernel are Linux's own, and of the files that can be watched Arch's.
pub const USUAL: [(Metric, f64); 6] = [
    (Metric::InputSensitivity, 0.0),
    (Metric::TweaksSwappiness, 60.0),
    (Metric::TweaksCachePressure, 100.0),
    (Metric::TweaksDirtyBackground, 10.0),
    (Metric::TweaksDirtyRatio, 20.0),
    (Metric::TweaksFileWatches, 524_288.0),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// What it is unless somebody changes it, where the page says that. The slider shows where it is.
    pub usual: Option<f64>,
    /// The only values to choose from, spread evenly, for what isn't even itself.
    stops: Vec<f64>,
}

impl Scale {
    pub fn of(metric: Metric) -> Scale {
        let (min, max, step) = metric.range().unwrap_or((0.0, 1.0, 1.0));
        let usual = USUAL.iter().find(|(of, _)| *of == metric).map(|(_, usual)| *usual);
        Scale { usual, ..Scale::new(min, max, step, metric.unit() == Some(Unit::Seconds) && max >= 3600.0) }
    }

    fn new(min: f64, max: f64, step: f64, times: bool) -> Scale {
        let fits = |v: &f64| (min..=max).contains(v) && (v - min) % step == 0.0;
        let stops = if times { TIMES.into_iter().filter(fits).collect() } else { Vec::new() };
        Scale { min, max, step, usual: None, stops }
    }

    /// How far along a value is, from 0 to 1. One that isn't a stop is between two.
    pub fn place(&self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max);
        let Some(next) = self.stops.iter().position(|&stop| stop >= v) else {
            return (v - self.min) / (self.max - self.min);
        };
        let Some(last) = next.checked_sub(1) else { return 0.0 };
        let part = (v - self.stops[last]) / (self.stops[next] - self.stops[last]);
        (last as f64 + part) / (self.stops.len() - 1) as f64
    }

    /// The value to choose that is nearest to there.
    pub fn at(&self, place: f64) -> f64 {
        let place = place.clamp(0.0, 1.0);
        if self.stops.is_empty() {
            return self.snap(self.min + place * (self.max - self.min));
        }
        self.stops[(place * (self.stops.len() - 1) as f64).round() as usize]
    }

    /// As [`Scale::at`], but near what is usual it is that: `near` is how near, as a share of the slider. It is
    /// never more than a step, or the values beside it could not be chosen.
    pub fn caught(&self, place: f64, near: f64) -> f64 {
        let near = near.min(self.step / (self.max - self.min));
        self.usual.filter(|usual| (self.place(*usual) - place).abs() <= near).unwrap_or_else(|| self.at(place))
    }

    /// Where a slider goes that was at `had` and is moved to `to`. One that was set past its end elsewhere, such
    /// as a volume of 125%, stays there: more of it would make it less.
    pub fn moved(&self, had: f64, to: f64) -> f64 {
        if had > self.max && to >= self.max || had < self.min && to <= self.min { had } else { to }
    }

    /// The value some steps up or down from one.
    pub fn stepped(&self, from: f64, steps: f64) -> f64 {
        if steps > 0.0 && from > self.max || steps < 0.0 && from < self.min {
            return from;
        }
        if self.stops.is_empty() {
            return self.snap(from + steps * self.step);
        }
        let count = steps.abs().round().max(1.0) as usize - 1;
        let next = if steps > 0.0 {
            self.stops.iter().filter(|&&stop| stop > from).nth(count).or(self.stops.last())
        } else {
            self.stops.iter().rev().filter(|&&stop| stop < from).nth(count).or(self.stops.first())
        };
        *next.unwrap_or(&from)
    }

    fn snap(&self, v: f64) -> f64 {
        let v = (self.min + ((v - self.min) / self.step).round() * self.step).clamp(self.min, self.max);
        // Without this 0.1 steps end in 0.30000000000000004.
        (v * 10_000.0).round() / 10_000.0
    }
}

/// What somebody typed for a value of a slider, whether it can have that or not. A time without a unit
/// is in minutes.
pub fn read(metric: Metric, text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let value = match metric.unit() {
        Some(Unit::Seconds) => time(&text),
        _ => {
            // Its own unit may be there, as it is written on the page.
            let own = pages::write(metric, &Value::Number(Scale::of(metric).max))
                .to_lowercase()
                .trim_start_matches(|c: char| !c.is_alphabetic() && !"%×/".contains(c))
                .to_string();
            let number = text.strip_suffix(own.as_str()).unwrap_or(&text);
            let number = if own == "×" { number.trim_end_matches('x') } else { number };
            // Counts have their digits in threes. Elsewhere a comma is what many have for a point.
            let comma = if metric.unit() == Some(Unit::Count) { "" } else { "." };
            let number = number.trim().replace(',', comma).replace('−', "-").parse::<f64>().ok();
            // It is told in percent, and is a part.
            number.map(|v| if metric.unit() == Some(Unit::Factor) && own == "%" { v / 100.0 } else { v })
        }
    };
    value.filter(|v| v.is_finite())
}

/// [`read`], as the nearest value that the slider can have. Otherwise what to type instead.
pub fn typed(metric: Metric, text: &str) -> Result<f64, String> {
    let scale = Scale::of(metric);
    let write = |v: f64| pages::write(metric, &Value::Number(v));
    let Some(value) = read(metric, text) else {
        return Err(match metric.unit() == Some(Unit::Seconds) {
            true => "Type a time, such as 7 min or 1 h 20 min".into(),
            false => format!("Type a number, such as {}", write(scale.at(0.5))),
        });
    };
    // Not what is off by the last digit of what the page says.
    if value < scale.min - scale.step / 2.0 {
        return Err(format!("The lowest value is {}", write(scale.min)));
    }
    if value > scale.max + scale.step / 2.0 {
        let most = if metric.unit() == Some(Unit::Seconds) { "longest time" } else { "highest value" };
        return Err(format!("The {most} is {}", write(scale.max)));
    }
    Ok(scale.snap(value))
}

/// What can be typed for a value of a slider.
pub fn range(metric: Metric) -> String {
    let scale = Scale::of(metric);
    let write = |v: f64| pages::write(metric, &Value::Number(v));
    match metric.unit() {
        Some(Unit::Seconds) if scale.min == 0.0 => {
            format!("Type a time up to {}, or 0 for never", write(scale.max))
        }
        _ => format!("Type a value from {} to {}", write(scale.min), write(scale.max)),
    }
}

/// When a reminder comes, as atmosd takes it: the whole minutes until then, which are up to a day, or a time of the
/// day such as "14:30", or two such times where both can be meant. Otherwise what to type instead.
pub fn reminder(text: &str) -> Result<String, String> {
    let text = text.trim().to_lowercase();
    if let Some((hour, minute)) = clock(&text) {
        let written = |hour: u32| format!("{hour:02}:{minute:02}");
        // "2:30" may be in the afternoon too. atmosd knows whether the clock here has one.
        let either = (1..=12).contains(&hour) && !text.starts_with('0') && !text.ends_with('m');
        return Ok(if either { [hour, (hour + 12) % 24].map(written).join("|") } else { written(hour) });
    }
    let Some(seconds) = time(&text).filter(|s| s.is_finite()) else {
        return Err("Type a time, such as 30 min, 1 h 20 min, or 14:30".into());
    };
    // Rather a little late than before what it is about.
    match (seconds / 60.0).ceil() {
        ..1.0 => Err("The shortest time is 1 min".into()),
        1440.1.. => Err("The longest time is 24 h".into()),
        minutes => Ok(minutes.to_string()),
    }
}

/// "14:30", "2:30 pm" or "2pm" as the hour and the minute.
fn clock(text: &str) -> Option<(u32, u32)> {
    let half = ["am", "pm"].into_iter().find(|half| text.ends_with(half));
    let digits = half.map_or(text, |half| text[..text.len() - half.len()].trim_end());
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) => (hour, Some(minute).filter(|m| m.len() == 2)?),
        None => (digits, half.map(|_| "00")?),
    };
    let number = |part: &str| part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse::<u32>().ok())?;
    let (hour, minute) = (number(hour)?, number(minute).filter(|m| *m < 60)?);
    match half {
        // Noon and midnight are the twelfth hours of their halves.
        Some(half) => (1..=12).contains(&hour).then(|| (hour % 12 + if half == "pm" { 12 } else { 0 }, minute)),
        None => (hour < 24).then_some((hour, minute)),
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
    use super::*;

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
            assert_eq!(typed(metric, text), Ok(want), "{text}");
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
            assert_eq!(typed(metric, text), Err(why.into()), "{text}");
        }
    }

    #[test]
    fn a_reminder_comes_after_some_minutes_or_at_a_time_of_the_day() {
        for (text, want) in [
            ("30", "30"),
            ("05", "5"),
            (" 1 H 20 ", "80"),
            ("1h 20min", "80"),
            ("1,5 hours", "90"),
            ("90 s", "2"),
            ("24 h", "1440"),
            ("14:30", "14:30"),
            (" 9:05", "09:05|21:05"),
            ("12:30", "12:30|00:30"),
            ("09:05", "09:05"),
            ("9:05 am", "09:05"),
            ("0:00", "00:00"),
            ("2:30 PM", "14:30"),
            ("2pm", "14:00"),
            ("12 am", "00:00"),
            ("12:15pm", "12:15"),
        ] {
            assert_eq!(reminder(text), Ok(want.into()), "{text}");
        }
        for text in ["soon", "-5", "", "24:30", "14:3", "14:60", "14:30 pm", "0 am", "pm", ":30", "+2:30", "1:20:30"] {
            assert_eq!(reminder(text), Err("Type a time, such as 30 min, 1 h 20 min, or 14:30".into()), "{text}");
        }
        assert_eq!(reminder("0"), Err("The shortest time is 1 min".into()));
        assert_eq!(reminder("24 h 1 min"), Err("The longest time is 24 h".into()));
    }

    /// What stands beside a slider can be left as it is, or typed again.
    #[test]
    fn every_value_is_read_as_it_is_written() {
        for &metric in Metric::ALL.iter().filter(|m| m.kind() == crate::metrics::Kind::Level && m.writable()) {
            let scale = Scale::of(metric);
            for place in [0.0, 0.2, 0.5, 0.9, 1.0] {
                let v = scale.at(place);
                let said = pages::write(metric, &Value::Number(v));
                let read = typed(metric, &said).unwrap_or_else(|e| panic!("{metric:?} {said}: {e}"));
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
        assert_eq!(
            (hour.stepped(300.0, 2.0), hour.stepped(3600.0, 1.0), hour.stepped(30.0, -5.0)),
            (900.0, 3600.0, 0.0)
        );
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
}
