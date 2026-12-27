//! Temperatures, fans and the memory of graphics cards.

use crate::metrics::{HardwareGraphicsRow, Metric, Reading, Unit};
use crate::pages::Entry;
use crate::pages::lists::{in_memory, whole};
use crate::state::AppState;

/// What each sensor measures, and how hot it may get, for those that say so. One that is as hot is a problem.
pub fn temperatures(s: &AppState) -> Vec<Entry> {
    let (now, limits) = (s.metrics.get(Metric::SensorsTemperature), s.metrics.get(Metric::SensorsLimits));
    let all = each(s, Metric::SensorsTemperature);
    // On some machines none does.
    if limits.numbers().next().is_none() {
        return all;
    }
    let entry = |entry: Entry| {
        let of = |reading: &Reading| reading.numbers().find(|(name, _)| *name == entry.key).map(|(_, v)| v);
        let limit = of(limits);
        let hot = of(now).zip(limit).is_some_and(|(now, limit)| now >= limit);
        entry.amount(limit.map_or(String::new(), |v| Unit::Celsius.format(v))).alert(hot)
    };
    all.into_iter().map(entry).collect()
}

pub fn fans(s: &AppState) -> Vec<Entry> {
    each(s, Metric::SensorsFans)
}

/// How much of its own memory each graphics card uses, of all that it has where that is known.
pub fn graphics_memory(s: &AppState) -> Vec<Entry> {
    let cards = s.metrics.table::<HardwareGraphicsRow>();
    let of = |entry: Entry| {
        let used = s.metrics.get(Metric::GpuMemoryUsed).numbers().find(|(name, _)| *name == entry.key)?.1;
        let all = cards.iter().find(|card| card.name == entry.key)?.memory.filter(|all| *all >= used && *all > 0.0)?;
        let value = format!("{} of {}", entry.value, whole(&in_memory(all)));
        Some(Entry { level: Some(used / all), ..entry }.value(value))
    };
    each(s, Metric::GpuMemoryUsed).into_iter().map(|entry| of(entry.clone()).unwrap_or(entry)).collect()
}

/// What each of several of a kind reads now, such as every fan.
fn each(s: &AppState, metric: Metric) -> Vec<Entry> {
    let unit = metric.unit().unwrap_or(Unit::Count);
    let entry = |(name, v): (&str, f64)| {
        let value = if unit == Unit::Rpm && v == 0.0 { "Stopped".into() } else { unit.format(v) };
        // In the order of what can be read, or those that say the same would change places all the time.
        Entry::new(name, name).value(value).weight(v.round())
    };
    s.metrics.get(metric).numbers().map(entry).collect()
}
