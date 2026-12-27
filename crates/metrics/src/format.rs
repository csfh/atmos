//! The number of a slider while it is moved, which atmosd isn't asked about. How to write it is what atmosd says.

use super::Unit;
use super::view::Format;

impl Format {
    pub fn write(&self, value: f64) -> String {
        if value == 0.0 && !self.zero.is_empty() {
            return self.zero.clone();
        }
        let value = if self.times == 0.0 { value } else { value * self.times };
        if self.time {
            return Unit::Seconds.format(value);
        }
        if self.threes {
            return Unit::Count.format(value) + &self.unit;
        }
        let decimals = usize::try_from(self.decimals).unwrap_or_default();
        let power = 10f64.powi(decimals as i32);
        // Adding zero turns -0 into 0.
        let rounded = (value * power).round() / power + 0.0;
        if self.short { format!("{rounded}{}", self.unit) } else { format!("{rounded:.decimals$}{}", self.unit) }
    }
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
}
