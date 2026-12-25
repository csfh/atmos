//! A single value of a metric.

use serde::{Deserialize, Serialize};

use super::Metric;

impl Metric {
    /// Whether two values of it are the same. A level may be read a little off from where it was set.
    pub fn alike(self, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => {
                (a - b).abs() < self.range().map_or(0.001, |(_, _, step)| step / 2.0)
            }
            _ => a == b,
        }
    }

    /// A value as the window writes it.
    pub fn format(self, value: &Value) -> String {
        match (value, self.unit()) {
            (Value::Number(v), Some(unit)) => unit.format(*v),
            (Value::Number(v), None) => v.to_string(),
            (Value::Flag(on), _) if self == Metric::CaptureRecording => {
                if *on { "Recording" } else { "Not recording" }.into()
            }
            (Value::Flag(on), _) => if *on { "On" } else { "Off" }.into(),
            (Value::Text(text), _) => text.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Flag(bool),
    Text(String),
}
