//! Adding, changing and removing what has a name: variables, apps, shortcuts, sequences, reminders and hooks.

use crate::hub::Hub;
use crate::metrics::{
    Action, AppsInstalledRow, Call, End, EnvironmentVariablesRow, InputComposeRow, KeysShortcutsRow, Metric, To,
};
use crate::pages;
use crate::state::AppState;
use crate::state::visits::Added;

/// A text that a call has for this.
fn given(call: &Call, which: &str) -> Option<String> {
    let given = call.args.iter().find(|(name, _)| *name == which)?.1.as_str()?;
    Some(given.to_string())
}

impl AppState {
    /// Sets or removes a variable. One that isn't the user's own is only covered by theirs, so taking that
    /// away brings it back.
    pub(crate) fn change_variable(&mut self, call: &Call) {
        /// What a message has room for.
        const SHORT: usize = 40;
        let Some(name) = given(call, "name") else { return self.metrics.run(call) };
        let all = self.metrics.table::<EnvironmentVariablesRow>();
        // A value is only told where it is no secret, as nobody knows of a new one.
        let open = all.iter().any(|r| r.name == name && !r.secret);
        let was = match all.into_iter().find(|r| r.mine && r.name == name) {
            Some(r) => Call::new(Action::EnvironmentSet).with("name", name.clone()).with("value", r.value),
            None => Call::new(Action::EnvironmentRemove).with("name", name.clone()),
        };
        let end = |call: Call| {
            let said = match given(&call, "value") {
                Some(_) if !open => format!("{name} is set again"),
                Some(value) if value.chars().count() <= SHORT => format!("{name} is “{value}” again"),
                Some(_) => format!("{name} is as it was"),
                None => format!("{name} is removed the next time you log in"),
            };
            (call, said)
        };
        self.change_row(&name, end(was), end(call.clone()));
    }

    /// Adds a web app or a terminal app. To take that back is to uninstall it, which must never hit another app: one that has the
    /// name already makes atmosd refuse this.
    pub(crate) fn add_app(&mut self, call: &Call) {
        let Some(name) = given(call, "name") else { return self.metrics.run(call) };
        let apps = self.metrics.table::<AppsInstalledRow>();
        let is = |other: &str| other.to_lowercase() == name.to_lowercase();
        if apps.is_empty() || apps.iter().any(|app| is(&app.id) || is(&app.name)) {
            return self.metrics.run(call);
        }
        let back = Call::new(Action::AppsUninstall).with("id", name.clone());
        let (gone, there) = (format!("{name} is uninstalled"), format!("{name} is added again"));
        self.change_row(&name, (back, gone), (call.clone(), there));
    }

    /// Adds, changes or removes a shortcut. On other pages than its own one can only be added.
    pub(crate) fn change_shortcut(&mut self, call: &Call) {
        let own = |keys: &str| {
            let r =
                self.metrics.table::<KeysShortcutsRow>().into_iter().find(|r| r.keys == keys && r.command.is_some());
            r.map(|r| (r.does, r.command.unwrap_or_default()))
        };
        let filled = |call: Call, keys: &str, (name, command): &(String, String)| {
            call.with("keys", keys).with("name", name.clone()).with("command", command.clone())
        };
        // They may be typed in any way. The list has them in one.
        let keys = given(call, "keys").and_then(|typed| pages::combination(&typed));
        let back = keys.clone().and_then(|keys| match call.action {
            Action::KeysAddShortcut => {
                let name = given(call, "name")?;
                Some((Call::new(Action::KeysRemoveShortcut).with("keys", keys), name, ["is removed", "is added again"]))
            }
            Action::KeysChangeShortcut => {
                let was = given(call, "was")?;
                let had = own(&was)?;
                let back = filled(Call::new(Action::KeysChangeShortcut).with("was", keys), &was, &had);
                Some((back, had.0, ["is as it was", "is changed again"]))
            }
            _ => {
                let had = own(&keys)?;
                let back = filled(Call::new(Action::KeysAddShortcut), &keys, &had);
                Some((back, had.0, ["is added again", "is removed"]))
            }
        });
        let Some((back, name, said)) = back else { return self.metrics.run(call) };
        let [back_said, said] = said.map(|is| format!("The shortcut “{name}” {is}"));
        self.change_row(&name, (back, back_said), (call.clone(), said));
        if let Some(keys) = keys.filter(|_| self.active_hub != Hub::Keybindings) {
            // Nothing else here would show it.
            let said = format!("{keys} was added as a shortcut for {name}");
            self.taken.insert(call.key(), (Hub::Keybindings, said));
        }
    }

    /// Adds, changes, or removes what the Compose key types.
    pub(crate) fn change_sequence(&mut self, call: &Call) {
        let had = |keys: &str| {
            let row = self.metrics.table::<InputComposeRow>().into_iter().find(|r| r.keys == keys && r.own);
            row.map(|r| r.text)
        };
        let keys = given(call, "keys").unwrap_or_default();
        let back = match call.action {
            Action::InputAddCompose => given(call, "text").map(|text| {
                (Call::new(Action::InputRemoveCompose).with("keys", keys), text, ["is removed", "is added again"])
            }),
            Action::InputChangeCompose => given(call, "was").and_then(|was| {
                let text = had(&was)?;
                let back = Call::new(Action::InputChangeCompose).with("was", keys).with("keys", was);
                Some((back.with("text", text.clone()).with("over", true), text, ["is as it was", "is changed again"]))
            }),
            _ => had(&keys).map(|text| {
                let back = Call::new(Action::InputAddCompose).with("keys", keys).with("text", text.clone());
                // It may have been there in place of a symbol of the system.
                let back = back.with("over", true);
                (back, text, ["is added again", "is removed"])
            }),
        };
        let Some((back, text, said)) = back else { return self.metrics.run(call) };
        let [back_said, said] = said.map(|is| format!("The sequence for “{text}” {is}"));
        self.change_row(&text, (back, back_said), (call.clone(), said));
    }

    /// Cancels a reminder. It comes back for the time that it was set for.
    pub(super) fn cancel_reminder(&mut self, call: &Call) {
        let at = call.args.iter().find(|(name, _)| *name == "at").and_then(|(_, at)| at.as_f64());
        let (Some(message), Some(at)) = (given(call, "message"), at) else { return self.metrics.run(call) };
        let back = Call::new(Action::NotificationsAddReminder).with("time", format!("@{:.0}", at / 1000.0));
        let [there, gone] = ["added again", "canceled"].map(|is| format!("The reminder “{message}” is {is}"));
        self.change_row(&message, (back.with("message", message.clone()), there), (call.clone(), gone));
    }

    /// Adds a hook script. It gets a file of the same name in the folder of its event.
    pub(crate) fn add_hook(&mut self, call: &Call) {
        let (event, file) = (given(call, "event").unwrap_or_default(), given(call, "file").unwrap_or_default());
        let name = file.rsplit('/').next().unwrap_or(&file).to_string();
        let path = format!("{event}.d/{name}");
        let back = Call::new(Action::HooksRemove).with("path", path.clone());
        let (gone, there) = (format!("The script {name} is removed"), format!("The script {name} is added again"));
        self.change_row(&name, (back, gone), (call.clone(), there));
        self.added = Some(Added {
            list: format!("list {}", Metric::HooksScripts.name()),
            name: pages::hook_title(&name),
            key: Some(path),
            had: None,
            by: call.key(),
            new: true,
            until: None,
        });
    }

    /// Changes a row in a way that can be taken back: by what it takes to have it as it was and as it
    /// is to be, and what to say once it is so again.
    pub(super) fn change_row(&mut self, of: &str, was: (Call, String), now: (Call, String)) {
        let key = now.0.key();
        // How it went the other way is no news any more.
        self.metrics.forget(&was.0.key());
        self.metrics.change(&now.0);
        let hub = pages::deed(now.0.action).map_or(self.active_hub, |(hub, _)| hub);
        let end = |(call, said)| End { to: To::Row(call, hub, of.into()), name: Some(said) };
        let (was, now) = (end(was), end(now));
        self.metrics.note(&key, was, now);
    }
}
