use crate::metrics::{Kind, Metric, Value};
use crate::pages;
use crate::ui::kit::said_width;

#[test]
fn a_slider_has_room_for_all_it_says() {
    /// How wide a character of a value is.
    const LETTER: f32 = 7.3;
    let sliders = Metric::ALL.iter().copied().filter(|m| m.writable() && m.kind() == Kind::Level);
    for metric in sliders {
        let Some((min, max, step)) = metric.range() else { continue };
        let steps = ((max - min) / step).round() as usize;
        for i in 0..=steps {
            let said = pages::write(metric, &Value::Number(min + i as f64 * step));
            let width = said.chars().count() as f32 * LETTER;
            assert!(width <= said_width(metric), "{}: {said}", metric.name());
        }
    }
}
