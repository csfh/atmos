use super::Scale;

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
    assert_eq!((hour.stepped(300.0, 2.0), hour.stepped(3600.0, 1.0), hour.stepped(30.0, -5.0)), (900.0, 3600.0, 0.0));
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
