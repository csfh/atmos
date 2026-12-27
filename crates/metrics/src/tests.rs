use super::{Reading, State, Unit, Value, span, storage, whole};

#[test]
fn long_times_are_told_in_months_and_years() {
    let hours = [(1.0, "1 hour"), (47.0, "47 hours"), (48.0, "2 days"), (900.0, "37 days"), (12_000.0, "16 months")];
    for (hours, want) in hours.into_iter().chain([(17_540.0, "2 years"), (26_000.0, "2 years")]) {
        assert_eq!(span(hours * 3600.0), want);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    for (days, want) in [(3.0, "3 d ago"), (59.0, "59 d ago"), (61.0, "2 months ago"), (412.0, "13 months ago")] {
        assert_eq!(Unit::Moment.format((now - days * 86_400.0) * 1000.0), want);
    }
}

#[test]
fn units_are_written_one_way() {
    for (unit, value, want) in [
        (Unit::Percent, 12.4, "12%"),
        (Unit::Count, 60.0, "60"),
        (Unit::Count, 4096.0, "4096"),
        (Unit::Count, 524_288.0, "524,288"),
        (Unit::Count, -1_048_576.0, "-1,048,576"),
        (Unit::Bytes, 512.0, "512 B"),
        (Unit::Bytes, 106_744_881_152.0, "99.4 GB"),
        (Unit::Bytes, 0.0, "0 B"),
        (Unit::Bytes, 999.0, "999 B"),
        (Unit::Bytes, 1000.0, "1.0 KB"),
        (Unit::Bytes, 99.96 * 1024.0, "100 KB"),
        (Unit::Bytes, 999.4 * 1024.0, "999 KB"),
        (Unit::Bytes, 999.6 * 1024.0, "1.0 MB"),
        (Unit::Bytes, 1024.0 * 1024.0, "1.0 MB"),
        (Unit::Bytes, 5000.0 * 1024f64.powi(4), "5000 TB"),
        (Unit::BytesPerSecond, 1500.0, "1.5 KB/s"),
        (Unit::BytesPerSecond, 999.6e3, "1.0 MB/s"),
        (Unit::Hertz, 5_100_000_000.0, "5.10 GHz"),
        (Unit::Celsius, 41.6, "42 °C"),
        (Unit::Seconds, 0.0, "0 s"),
        (Unit::Seconds, 300.0, "5 min"),
        (Unit::Seconds, 4800.0, "1 h 20 min"),
        (Unit::Seconds, 86_460.0, "1 d"),
        (Unit::Factor, 1.25, "1.25"),
        (Unit::Factor, 2.0, "2"),
    ] {
        assert_eq!(unit.format(value), want);
    }
}

/// A drive has the size that is printed on it, and memory too, though they count differently.
#[test]
fn drives_and_memory_have_the_size_on_their_label() {
    assert_eq!(storage(4_000_787_030_016.0), "4.0 TB");
    assert_eq!(storage(1_000_204_886_016.0), "1.0 TB");
    assert_eq!(storage(512_110_190_592.0), "512 GB");
    assert_eq!(Unit::Bytes.format(16.0 * 1024f64.powi(3)), "16.0 GB");
    assert_eq!(whole(&storage(4_000_787_030_016.0)), "4 TB");
    assert_eq!(whole(&storage(2_143_281_152.0)), "2.1 GB");
    assert_eq!(whole(&storage(500_107_862_016.0)), "500 GB");
}

#[test]
fn losing_atmosd_keeps_what_was_read() {
    let mut had =
        Reading { state: State::Ok, at: 1, values: [(String::new(), Value::Number(4.0))].into(), ..Reading::default() };
    let mut never = Reading::default();
    // A table with no rows was read all the same.
    let mut empty = Reading { state: State::Ok, at: 1, ..Reading::default() };
    // This machine still has none.
    let why = Some("no battery".to_string());
    let mut lacks = Reading { state: State::Unavailable, at: 1, reason: why.clone(), ..Reading::default() };
    [&mut empty, &mut had, &mut never, &mut lacks].into_iter().for_each(Reading::lose);
    assert_eq!(empty.state, State::Stale);
    assert_eq!((had.state, had.number(), &had.reason), (State::Stale, Some(4.0), &None));
    assert_eq!((never.state, never.value()), (State::Pending, None));
    assert_eq!((lacks.state, lacks.reason), (State::Unavailable, why));
}
