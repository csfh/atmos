//! How long before now a time on a chart was.

use atmos_protocol::view::Plot;

use crate::theme::type_;

/// In milliseconds.
const HOUR: i64 = 60 * 60 * 1000;

/// In the words of the axis and no closer than its readings tell: `36 minutes ago`, `12 hours 35 minutes ago`,
/// `18 days 1 hour ago`.
pub(super) fn ago(plot: &Plot, time: i64) -> String {
    let minutes = ((plot.to - time) as f64 / 60_000.0).max(0.0);
    let parts = if plot.step < HOUR {
        let minutes = minutes.round() as u64;
        [(minutes / 60, "hour"), (minutes % 60, "minute")]
    } else {
        let hours = (minutes / 60.0).round() as u64;
        [(hours / 24, "day"), (hours % 24, "hour")]
    };
    let said: Vec<_> = parts
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n} {unit}{}", if n == 1 { "" } else { "s" }))
        .collect();
    if said.is_empty() { "Just now".into() } else { format!("{} ago", said.join(" ")) }
}

/// Room for any time of a chart, so that what tells it keeps its width on the way.
pub(super) fn ago_width(plot: &Plot) -> f32 {
    let longest = match plot.to - plot.from {
        _ if plot.step >= HOUR => "28 days 20 hours ago",
        length if length > HOUR => "20 hours 48 minutes ago",
        _ => "48 minutes ago",
    };
    rune::text::advance(longest, type_::STRONG).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_told_as_closely_as_the_readings_are() {
        const MINUTE: i64 = 60 * 1000;
        let to = 1_800_000_000_000;
        // How long a chart is and each of its steps, as atmosd has them.
        let (hour, day, month) = ((HOUR, MINUTE), (24 * HOUR, 5 * MINUTE), (30 * 24 * HOUR, 2 * HOUR));
        for ((length, step), before, want) in [
            (hour, 0, "Just now"),
            (hour, 20 * 1000, "Just now"),
            (hour, 36 * MINUTE + 17_000, "36 minutes ago"),
            (hour, HOUR, "1 hour ago"),
            (day, 5 * MINUTE, "5 minutes ago"),
            (day, 61 * MINUTE, "1 hour 1 minute ago"),
            (day, 12 * HOUR + 35 * MINUTE, "12 hours 35 minutes ago"),
            // As the axis says it.
            (day, 24 * HOUR, "24 hours ago"),
            (month, 15 * HOUR + 20 * MINUTE, "15 hours ago"),
            (month, 18 * 24 * HOUR + HOUR, "18 days 1 hour ago"),
            (month, 30 * 24 * HOUR, "30 days ago"),
        ] {
            let plot = Plot { from: to - length, to, step, ..Plot::default() };
            assert_eq!(ago(&plot, to - before), want);
            // Any other time takes no more room.
            for minute in 0..length / MINUTE {
                let said = ago(&plot, to - minute * MINUTE);
                let width = rune::text::advance(&said, type_::STRONG);
                assert!(width <= ago_width(&plot).max(108.0) + 0.5, "{said}: {width}");
            }
        }
    }
}
