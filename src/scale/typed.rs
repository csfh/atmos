//! What somebody types for the value of a slider.

use crate::metrics::Unit;
use crate::state::Lever;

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
