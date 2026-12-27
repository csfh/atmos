//! Where the values of a slider are along it.

use super::view::Scale;

impl Scale {
    /// How far along a value is, from 0 to 1. One that isn't a stop is between two.
    pub fn place(&self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max.max(self.min));
        let Some(next) = self.stops.iter().position(|&stop| stop >= v) else {
            return if self.max > self.min { (v - self.min) / (self.max - self.min) } else { 0.0 };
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
        if self.step <= 0.0 {
            return v;
        }
        let v = (self.min + ((v - self.min) / self.step).round() * self.step).clamp(self.min, self.max.max(self.min));
        // Without this 0.1 steps end in 0.30000000000000004.
        (v * 10_000.0).round() / 10_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::Scale;

    #[test]
    fn stops_are_each_as_far_along_as_the_next() {
        let stops = vec![0.0, 30.0, 60.0, 300.0, 600.0, 900.0, 3600.0];
        let hour = Scale { min: 0.0, max: 3600.0, step: 30.0, stops, ..Scale::default() };
        for (i, &stop) in hour.stops.iter().enumerate() {
            let place = i as f64 / (hour.stops.len() - 1) as f64;
            assert!((hour.place(stop) - place).abs() < 1e-9 && hour.at(place) == stop, "{stop}");
        }
        assert_eq!((hour.at(0.0), hour.at(1.0)), (0.0, 3600.0));
        // One that was set elsewhere is between its neighbors, and the keys go to them.
        assert!(hour.place(300.0) < hour.place(420.0) && hour.place(420.0) < hour.place(600.0));
        assert_eq!((hour.stepped(420.0, 1.0), hour.stepped(420.0, -1.0)), (600.0, 300.0));
        assert_eq!(
            (hour.stepped(300.0, 2.0), hour.stepped(3600.0, 1.0), hour.stepped(30.0, -5.0)),
            (900.0, 3600.0, 0.0)
        );
    }

    #[test]
    fn others_are_even() {
        let scale = Scale { min: -1.0, max: 1.0, step: 0.1, ..Scale::default() };
        assert_eq!((scale.place(0.0), scale.at(0.5), scale.at(0.649)), (0.5, 0.0, 0.3));
        assert_eq!((scale.stepped(0.2, 1.0), scale.stepped(1.0, 1.0), scale.stepped(0.0, -3.0)), (0.3, 1.0, -0.3));
        assert_eq!(scale.place(5.0), 1.0);
    }

    #[test]
    fn what_was_set_past_the_end_stays_there() {
        let volume = Scale { max: 100.0, step: 1.0, ..Scale::default() };
        assert_eq!((volume.moved(125.0, 100.0), volume.moved(125.0, 90.0)), (125.0, 90.0));
        assert_eq!((volume.stepped(125.0, 1.0), volume.stepped(125.0, -1.0)), (125.0, 100.0));
    }
}
