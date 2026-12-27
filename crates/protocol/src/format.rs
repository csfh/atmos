//! The number of a slider while it is moved, which atmosd isn't asked about. How to write it is what atmosd says.

use super::view::Format;

impl Format {
    pub fn write(&self, value: f64) -> String {
        if value == 0.0 && !self.zero.is_empty() {
            return self.zero.clone();
        }
        let value = if self.times == 0.0 { value } else { value * self.times };
        if self.time {
            return duration(value);
        }
        if self.threes {
            return grouped(value) + &self.unit;
        }
        let decimals = usize::try_from(self.decimals).unwrap_or_default();
        let power = 10f64.powi(decimals as i32);
        // Adding zero turns -0 into 0.
        let rounded = (value * power).round() / power + 0.0;
        if self.short { format!("{rounded}{}", self.unit) } else { format!("{rounded:.decimals$}{}", self.unit) }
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

/// The two largest parts of a time: `45 s`, `5 min`, `1 h 20 min`, `3 d 4 h`.
fn duration(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    let parts = [(s / 86_400, "d"), (s % 86_400 / 3600, "h"), (s % 3600 / 60, "min"), (s % 60, "s")];
    let first = parts.iter().position(|(n, _)| *n > 0).unwrap_or(3);
    let shown = parts[first..].iter().take(2).filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n} {unit}"));
    let shown: Vec<_> = shown.collect();
    if shown.is_empty() { "0 s".into() } else { shown.join(" ") }
}

#[cfg(test)]
mod tests {
    use super::Format;

    #[test]
    fn a_number_is_written_as_atmosd_says() {
        let percent = Format { times: 100.0, unit: "%".into(), ..Format::default() };
        assert_eq!((percent.write(0.65), percent.write(-0.001)), ("65%".into(), "0%".into()));
        let factor = Format { decimals: 2, short: true, ..Format::default() };
        assert_eq!(
            (factor.write(1.5), factor.write(1.666), factor.write(1.0)),
            ("1.5".into(), "1.67".into(), "1".into())
        );
        let time = Format { time: true, zero: "Never".into(), ..Format::default() };
        assert_eq!((time.write(0.0), time.write(5400.0)), ("Never".into(), "1 h 30 min".into()));
        let watts = Format { decimals: 1, unit: " W".into(), ..Format::default() };
        assert_eq!(watts.write(4.0), "4.0 W");
    }

    #[test]
    fn counts_and_times_are_short() {
        let count = Format { threes: true, unit: " files".into(), ..Format::default() };
        for (value, want) in [(4096.0, "4096 files"), (524_288.0, "524,288 files"), (-1_048_576.0, "-1,048,576 files")]
        {
            assert_eq!(count.write(value), want);
        }
        let time = Format { time: true, ..Format::default() };
        for (value, want) in [(0.0, "0 s"), (300.0, "5 min"), (4800.0, "1 h 20 min"), (86_460.0, "1 d")] {
            assert_eq!(time.write(value), want);
        }
    }
}
