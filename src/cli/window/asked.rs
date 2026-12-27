//! What another start of Atmos asks the open window for.

use serde_json::{Value as Json, json};

use crate::state::Goal;

#[derive(Clone, PartialEq, Debug)]
pub struct Asked {
    /// None leaves it as it is.
    pub goal: Option<Goal>,
    /// What lets the window come to the front, if whoever started Atmos gave it that.
    pub token: String,
}

impl Asked {
    pub(super) fn write(&self) -> Json {
        json!({"call": self.goal.as_ref().map(Goal::write), "token": self.token})
    }

    pub(super) fn read(sent: &Json) -> Asked {
        let text = |name: &str| sent[name].as_str().unwrap_or_default();
        Asked { goal: Goal::read(text("call")), token: text("token").into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Hub;

    #[test]
    fn what_is_asked_arrives() {
        for goal in [Some(Goal::Page(Hub::Sound)), None] {
            let asked = Asked { goal, token: "a token".into() };
            assert_eq!(Asked::read(&asked.write()), asked);
        }
    }
}
