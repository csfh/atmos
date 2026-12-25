//! How numbers are written, by what they are of.

use super::Unit;

impl Unit {
    /// A value as the window writes it. Every page formats through this.
    pub fn format(self, value: f64) -> String {
        match self {
            Unit::Percent => format!("{value:.0}%"),
            Unit::Bytes => size(value, 1024.0),
            Unit::BytesPerSecond => format!("{}/s", storage(value)),
            Unit::Celsius => format!("{value:.0} °C"),
            Unit::Hertz if value >= 1e9 => format!("{:.2} GHz", value / 1e9),
            Unit::Hertz if value >= 1e6 => format!("{:.0} MHz", value / 1e6),
            Unit::Hertz => format!("{value:.0} Hz"),
            Unit::Watts => format!("{value:.1} W"),
            Unit::Rpm => format!("{value:.0} RPM"),
            Unit::Seconds => duration(value),
            Unit::Milliseconds if value < 10.0 => format!("{value:.1} ms"),
            Unit::Milliseconds => format!("{value:.0} ms"),
            Unit::Count => grouped(value),
            Unit::Volts => format!("{value:.2} V"),
            Unit::Pixels => format!("{value:.0} px"),
            Unit::Points => format!("{value:.0} pt"),
            Unit::Kelvin => format!("{value:.0} K"),
            Unit::PerSecond => format!("{value:.0}/s"),
            Unit::BitsPerSecond if value >= 1e9 => format!("{:.1} Gbit/s", value / 1e9),
            Unit::BitsPerSecond => format!("{:.1} Mbit/s", value / 1e6),
            Unit::Factor => format!("{}", (value * 100.0).round() / 100.0),
            Unit::Moment => since(value),
        }
    }
}

/// A count, with its digits in threes from five on: `100`, `4096`, `524,288`.
fn grouped(value: f64) -> String {
    let digits = format!("{value:.0}");
    let first = usize::from(digits.starts_with('-'));
    if digits.len() - first < 5 {
        return digits;
    }
    let mut out = String::new();
    for (i, c) in digits.char_indices() {
        if i > first && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How much a drive or a file holds. As on the label of a drive, a kilobyte is 1000 bytes, and so it is for
/// speeds. In memory, which is [`Unit::Bytes`], it is 1024: a module of 16 GB says so too.
pub fn storage(value: f64) -> String {
    size(value, 1000.0)
}

/// The size of something that keeps it, such as a drive: `4 TB`, as on its label, and not `4.0 TB`. A decimal
/// that says nothing is only there to keep the width of a reading.
pub fn whole(size: String) -> String {
    size.replacen(".0 ", " ", 1)
}

/// With a decimal up to 100, where it still tells something: `1.5 KB`, `250 MB`. Never with more
/// than three digits, so that a reading keeps its width and the larger of two looks larger.
pub(super) fn size(value: f64, thousand: f64) -> String {
    let (mut value, mut unit) = (value, "B");
    for larger in ["KB", "MB", "GB", "TB"] {
        // What rounds to 1000 is about one of the next.
        if value < 999.5 {
            break;
        }
        (value, unit) = (value / thousand, larger);
    }
    let decimals = usize::from(unit != "B" && value < 99.95);
    format!("{value:.decimals$} {unit}")
}

/// The two largest parts of a time: `45 s`, `5 min`, `1 h 20 min`, `3 d 4 h`.
fn duration(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    let parts = [(s / 86_400, "d"), (s % 86_400 / 3600, "h"), (s % 3600 / 60, "min"), (s % 60, "s")];
    let first = parts.iter().position(|(n, _)| *n > 0).unwrap_or(3);
    let shown = parts[first..].iter().take(2).filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n} {unit}"));
    let shown: Vec<_> = shown.collect();
    if shown.is_empty() { "0 s".into() } else { shown.join(" ") }
}

/// From here on a time is told in months: nobody knows how long 412 days are.
const MONTHS: f64 = 60.0 * 86_400.0;

/// A long time in one word people know: `5 hours`, `20 days`, `16 months`, `3 years`.
pub fn span(seconds: f64) -> String {
    let days = seconds.max(0.0) / 86_400.0;
    // Only what has passed counts: almost three years are two.
    let (n, unit) = match days {
        d if d < 2.0 => (d * 24.0, "hour"),
        d if seconds < MONTHS => (d, "day"),
        d if d < 730.5 => (d / 30.4375, "month"),
        d => (d / 365.25, "year"),
    };
    let n = (n + 1e-6).floor();
    format!("{n:.0} {unit}{}", if n == 1.0 { "" } else { "s" })
}

/// How long ago a moment was, in Unix milliseconds.
pub(super) fn since(moment: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let ago = now - moment / 1000.0;
    // One part is enough here.
    let one = |s: f64| duration(s).split(' ').take(2).collect::<Vec<_>>().join(" ");
    match ago {
        a if a < -1.0 => format!("in {}", one(-a)),
        a if a < 60.0 => "Just now".into(),
        a if a < MONTHS => format!("{} ago", one(a)),
        a => format!("{} ago", span(a)),
    }
}
