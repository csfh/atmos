//! What controls ask atmosd for.

use serde_json::{Value as Json, json};

use super::view::{Call, Pick, Slide};

/// What a choice or a number is given as where it is not the argument of an action, but the value of a setting.
const VALUE: &str = "value";

impl Call {
    /// Has a setting be this.
    pub fn set(setting: &str, to: impl Into<Json>) -> Call {
        Call { op: "metrics.set".into(), name: setting.into(), value: to.into(), key: setting.into() }
    }

    /// The request that atmosd is sent, without its id.
    pub fn request(&self) -> Json {
        let mut body = json!({"op": self.op});
        if !self.name.is_empty() {
            body["key"] = json!(self.name);
        }
        if !self.value.is_null() {
            body["value"] = self.value.clone();
        }
        body
    }

    /// Whether this is about the same thing, whatever it does with that.
    pub fn is_like(&self, other: &Call) -> bool {
        self.op == other.op && self.key == other.key
    }

    /// The same with this as its value, or as one of its arguments.
    pub fn with(&self, into: &str, value: Json) -> Call {
        let mut call = self.clone();
        if into == VALUE && !call.value.is_object() {
            call.value = value;
            return call;
        }
        if !call.value.is_object() {
            call.value = json!({});
        }
        call.value[into] = value;
        call
    }

    /// What [`Call::with`] has put in.
    fn given(&self, into: &str) -> &Json {
        if self.value.is_object() { &self.value[into] } else { &self.value }
    }
}

impl Pick {
    /// What choosing this asks for.
    pub fn call(&self, value: &str) -> Call {
        self.other.get(value).cloned().unwrap_or_else(|| self.does.with(&self.into, value.into()))
    }
}

impl Slide {
    /// What moving it there asks for.
    pub fn call(&self, to: f64) -> Call {
        self.does.with(&self.into, if self.as_text { to.to_string().into() } else { to.into() })
    }

    /// Where a call that it made moves it.
    pub fn asked_for(&self, call: &Call) -> Option<f64> {
        let to = call.given(&self.into);
        to.as_f64().or_else(|| to.as_str()?.parse().ok())
    }

    /// What it says of a value.
    pub fn says(&self, value: Option<f64>) -> String {
        value.map_or_else(|| self.none.clone(), |value| self.scale.write.write(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(name: &str) -> Call {
        Call { op: "metrics.set".into(), name: name.into(), key: name.into(), ..Call::default() }
    }

    #[test]
    fn a_setting_gets_its_value_and_an_action_its_argument() {
        let output = Pick { does: setting("audio.output"), into: VALUE.into(), ..Pick::default() };
        assert_eq!(output.call("usb").request(), json!({"op": "metrics.set", "key": "audio.output", "value": "usb"}));

        let does = Call { op: "actions.run".into(), value: json!({"workspace": 3}), ..setting("workspaces.assign") };
        let mut display = Pick { does, into: "display".into(), ..Pick::default() };
        assert_eq!(display.call("DP-1").value, json!({"workspace": 3, "display": "DP-1"}));
        display.other.insert(String::new(), setting("workspaces.release"));
        assert_eq!(display.call("").name, "workspaces.release");
    }

    #[test]
    fn a_slider_knows_where_its_own_calls_move_it() {
        for as_text in [false, true] {
            let slide = Slide { does: setting("a.level"), into: VALUE.into(), as_text, ..Slide::default() };
            let call = slide.call(0.5);
            assert!(call.is_like(&slide.does) && !call.is_like(&setting("a.other")));
            assert_eq!((slide.asked_for(&call), call.value.is_string()), (Some(0.5), as_text));
        }
    }
}
