//! Changes: making them, keeping them, and taking them back.

use super::AppState;
use super::visits::Added;
use crate::arrange::{self, Screen};
use crate::hub::Hub;
use crate::metrics::{
    Action, AppsInstalledRow, AtmosChangesRow, AtmosTrialsRow, Call, DisplaysConnectedRow, DockPinnedRow, End,
    EnvironmentVariablesRow, InputComposeRow, KeysShortcutsRow, Metric, To, Value, Work, WorkspacesRulesRow,
};
use crate::pages::{self, Item, Pick};

/// Displays that were moved, until atmosd says where they are now.
pub struct Arranged {
    /// The key of that change.
    pub key: String,
    pub from: Vec<Screen>,
    pub to: Vec<Screen>,
}

/// A text that a call has for this.
fn given(call: &Call, which: &str) -> Option<String> {
    let given = call.args.iter().find(|(name, _)| *name == which)?.1.as_str()?;
    Some(given.to_string())
}

impl AppState {
    /// Flips the switch of a row, by what it is for and what the row is called.
    pub fn flip(&mut self, call: &Call, what: &str, of: &str) {
        let end = |call: Call, on: bool| {
            let said = format!("“{what}” is {} again for {of}", if on { "on" } else { "off" });
            (call, said)
        };
        let on = call.turns_on();
        let was = self.unassigned(call).unwrap_or_else(|| call.opposite());
        self.change_row(of, end(was, !on), end(call.clone(), on));
    }

    /// What takes back the assignment of a workspace that has no display yet: it had none before, and not
    /// only wasn't kept open there. And what takes back that it has none any more.
    fn unassigned(&self, call: &Call) -> Option<Call> {
        let (_, workspace) = call.args.iter().find(|(name, _)| *name == "workspace")?;
        let workspace = workspace.as_str()?;
        let rules = self.metrics.table::<WorkspacesRulesRow>();
        if call.action == Action::WorkspacesRelease {
            let assign = Call::new(Action::WorkspacesAssign).with("workspace", workspace);
            if let Some(asked) = self.metrics.asked(&assign).filter(|asked| asked.action == assign.action) {
                return Some(asked.clone());
            }
            let rule = rules.iter().find(|rule| rule.workspace == workspace)?;
            return Some(assign.with("display", rule.display.as_str()).with("persistent", rule.persistent));
        }
        let assigned = rules.iter().any(|rule| rule.workspace == workspace && !rule.display.is_empty());
        (!assigned).then(|| Call::new(Action::WorkspacesRelease).with("workspace", workspace))
    }

    /// Chooses an option of the picker of a row.
    pub fn choose(&mut self, pick: &Pick, value: &str, of: &str) {
        if value == pick.now {
            return;
        }
        if !pick.goes_back {
            return self.run(&(pick.choose)(value));
        }
        let end = |value: &str| {
            let option = pick.options.iter().find(|option| option.value == value);
            let name = option.map_or(value, |option| &option.label);
            ((pick.choose)(value), format!("{} of {of} is back to {name}", pick.label))
        };
        self.change_row(of, end(&pick.now), end(value));
    }

    /// Sets or removes a variable. One that isn't the user's own is only covered by theirs, so taking that
    /// away brings it back.
    pub(super) fn change_variable(&mut self, call: &Call) {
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
    pub(super) fn add_app(&mut self, call: &Call) {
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
    pub(super) fn change_shortcut(&mut self, call: &Call) {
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
    pub(super) fn change_sequence(&mut self, call: &Call) {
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
    fn cancel_reminder(&mut self, call: &Call) {
        let at = call.args.iter().find(|(name, _)| *name == "at").and_then(|(_, at)| at.as_f64());
        let (Some(message), Some(at)) = (given(call, "message"), at) else { return self.metrics.run(call) };
        let back = Call::new(Action::NotificationsAddReminder).with("time", format!("@{:.0}", at / 1000.0));
        let [there, gone] = ["added again", "canceled"].map(|is| format!("The reminder “{message}” is {is}"));
        self.change_row(&message, (back.with("message", message.clone()), there), (call.clone(), gone));
    }

    /// Adds a hook script. It gets a file of the same name in the folder of its event.
    pub(super) fn add_hook(&mut self, call: &Call) {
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
    fn change_row(&mut self, of: &str, was: (Call, String), now: (Call, String)) {
        let key = now.0.key();
        // How it went the other way is no news any more.
        self.metrics.forget(&was.0.key());
        self.metrics.change(&now.0);
        let hub = pages::deed(now.0.action).map_or(self.active_hub, |(hub, _)| hub);
        let end = |(call, said)| End { to: To::Row(call, hub, of.into()), name: Some(said) };
        let (was, now) = (end(was), end(now));
        self.metrics.note(&key, was, now);
    }

    /// Keeps the change on trial that ends first, or takes it back. False if there is none that can
    /// be seen. A key that is still held doesn't answer the next one as well.
    pub fn answer_trial(&mut self, keep: bool, held: bool) -> bool {
        let trials = self.metrics.table::<AtmosTrialsRow>();
        let Some(first) = trials.first().filter(|_| self.overlay.is_none()) else { return false };
        let work = self.metrics.work(&format!("trial {}", first.name));
        let settled = matches!(work, Some(Work::Busy | Work::Done(_) | Work::Partly(_)));
        if !held && !settled {
            self.metrics.settle_trial(&first.name, keep);
        }
        true
    }

    /// Takes back what was changed last in this window, and what was before it the next time. Going
    /// `forth` makes it again. False if there is nothing. A key that is still held goes only one step.
    pub fn take_back(&mut self, forth: bool, held: bool) -> bool {
        // A text has its own way back.
        let typing = self.search.focused || self.fields.values().any(|edit| edit.focused);
        !typing && !held && self.go_over(forth)
    }

    /// What [`AppState::go_over`] would take back, or make again. None while something is on trial, which
    /// has a way back of its own.
    pub fn next_over(&self, forth: bool) -> Option<String> {
        if !self.metrics.table::<AtmosTrialsRow>().is_empty() {
            return None;
        }
        let end = self.metrics.next(forth)?;
        Some(match &end.to {
            To::Set(metric, _) => {
                let hub = pages::home_of(*metric).map_or(self.active_hub, |found| found.hub);
                pages::place_of(hub, metric.name()).map_or(hub.label(), |(label, _)| label).into()
            }
            To::Level(..) => format!("Brightness of {}", end.name.as_deref().unwrap_or("the display")),
            To::Row(.., of) => pages::capital(of),
        })
    }

    /// [`AppState::take_back`], wherever the keyboard is.
    pub fn go_over(&mut self, forth: bool) -> bool {
        // Without atmosd it would only fail, and not be there to be made again.
        if self.overlay.is_some() || self.alone() {
            return false;
        }
        self.settle_nudge();
        let Some((End { to, name }, until)) = self.metrics.go(forth) else { return false };
        let (key, hub, said) = match &to {
            To::Set(metric, value) => {
                let hub = pages::home_of(*metric).map_or(self.active_hub, |found| found.hub);
                let value = name.unwrap_or_else(|| pages::named(self, *metric, value));
                let said = if forth { format!("Changed to {value} again") } else { format!("Back to {value}") };
                (metric.name().to_string(), hub, said)
            }
            To::Level(lever, value) => {
                let (of, value) = (name.unwrap_or_default(), pages::write(lever.metric, &Value::Number(*value)));
                let is = if forth { format!("{value} again") } else { format!("back to {value}") };
                let (hub, what) = lever.called(&of);
                (lever.call(0.0).key(), hub, format!("{what} is {is}"))
            }
            To::Row(call, hub, _) => (call.key(), *hub, name.unwrap_or_default()),
        };
        match to {
            To::Set(metric, value) => self.metrics.put_back(metric, value),
            To::Level(lever, value) => {
                self.metrics.run(&lever.call(value));
                let (table, column) = lever.told_in();
                self.metrics.suppose(table, &lever.item, column, value);
            }
            To::Row(call, ..) => {
                // What was said of the way there may be under another key, and isn't so any more.
                if let To::Row(other, ..) = until.to {
                    let other = other.key();
                    self.toasts.retain(|toast| toast.key != other);
                    self.metrics.forget(&other);
                }
                self.metrics.change(&call);
            }
        }
        self.taken.insert(key, (hub, said));
        // Its button has nothing left to say, and can't tell when the pointer leaves it.
        if self.next_over(forth).is_none() {
            self.tip = None;
        }
        true
    }

    /// Lets the controls say how their last changes went. Says whether any now says something else.
    pub fn know(&mut self) -> bool {
        let known = self.metrics.over().map(|(key, work)| (key.clone(), work.clone())).collect();
        self.known_at = None;
        std::mem::replace(&mut self.known, known) != self.known
    }

    /// Sets a setting from the page that is open, which may not be its own. What it is now is in the log then, and
    /// is needed to take this back.
    pub fn set_here(&mut self, metric: Metric, value: Value) {
        let last = || {
            let all = self.metrics.table::<AtmosChangesRow>();
            pages::logged(metric, &all.iter().find(|row| row.name == metric.name())?.now)
        };
        let was = self.metrics.value(metric).cloned().or_else(last);
        self.metrics.set_from(metric, was, value);
    }

    /// Asks for an action of a button.
    pub fn run(&mut self, call: &Call) {
        // The same as a switch, on this page or on another.
        if let Some((what, of)) = self.switch_of(call) {
            return self.flip(call, what, &of);
        }
        if let (Action::ProfilesUse, Some(name)) = (call.action, call.args.first().and_then(|(_, name)| name.as_str()))
        {
            return self.use_settings(call, &format!("profile {name}"));
        }
        if matches!(call.action, Action::DockPin | Action::DockUnpin) {
            return self.pin(call);
        }
        if call.action == Action::NotificationsCancelReminder {
            return self.cancel_reminder(call);
        }
        if call.action == Action::AppsUninstall {
            self.metrics.forget_undo(call);
        }
        self.metrics.run(call);
        if call.action == Action::DisksEject {
            // Its row goes, and with it the place that would say so.
            self.left.insert(call.key(), self.active_hub);
        }
    }

    /// The apps in the dock, in the order that was asked for last.
    pub fn docked(&self) -> Vec<String> {
        let mut all: Vec<_> = self.metrics.table::<DockPinnedRow>().into_iter().map(|r| r.id).collect();
        for call in self.metrics.all_asked() {
            let (Action::DockPin | Action::DockMove, [(_, id), (_, at)]) = (call.action, &call.args[..]) else {
                continue;
            };
            let Some((id, at)) = id.as_str().zip(at.as_u64()) else { continue };
            all.retain(|other| other != id);
            all.insert((at as usize).min(all.len()), id.into());
        }
        all
    }

    /// Has an app of the dock go `to` another place among them.
    pub fn move_app(&mut self, id: &str, to: usize) {
        let all = self.docked();
        let Some(at) = all.iter().position(|other| other == id).filter(|&at| at != to && to < all.len()) else {
            return;
        };
        let go = |to: usize| Call::new(Action::DockMove).with("id", id).with("at", to);
        let name = self.app_name(id);
        let (back, there) = (format!("{name} is back in its place in the dock"), format!("{name} is moved again"));
        self.moved_app = Some((id.into(), format!("{name}, {} of {}", to + 1, all.len())));
        self.change_row(&name, (go(at), back), (go(to), there));
    }

    fn app_name(&self, id: &str) -> String {
        let apps = self.metrics.table::<AppsInstalledRow>();
        apps.into_iter().find(|app| app.id == id).map_or_else(|| id.to_string(), |app| app.name)
    }

    /// Adds an app to the dock, or removes it. One that comes back does so where it was.
    fn pin(&mut self, call: &Call) {
        let Some(id) = call.args.first().and_then(|(_, id)| id.as_str()) else { return };
        let name = self.app_name(id);
        let back = match call.action {
            Action::DockPin => Call::new(Action::DockUnpin).with("id", id),
            _ => {
                let at = self.docked().iter().position(|other| other == id).unwrap_or(0);
                Call::new(Action::DockPin).with("id", id).with("at", at)
            }
        };
        let end = |call: Call| {
            let is = if call.action == Action::DockPin { "in the dock again" } else { "removed from the dock again" };
            (call, format!("{name} is {is}"))
        };
        self.change_row(&name, end(back), end(call.clone()));
        if self.active_hub != Hub::Bar {
            // Nothing else here would show it.
            let how = if call.action == Action::DockPin { "added to" } else { "removed from" };
            self.taken.insert(call.key(), (Hub::Bar, format!("{name} was {how} the dock")));
        }
    }

    /// Uses the settings of a profile or a file. All that this changes is taken back at once: atmosd remembers
    /// what it was, by a name that no other window gives it.
    pub(super) fn use_settings(&mut self, call: &Call, what: &str) {
        let name = format!("{}-{}", std::process::id(), self.metrics.next_job());
        let back = Call::new(Action::ProfilesRestore).with("as", name.as_str());
        let there = call.clone().with("as", name);
        let said = format!("Your settings are back to how they were before you used the {what}");
        self.change_row(what, (back, said), (there, format!("The {what} is used again")));
    }

    /// The switch that this would flip: what that is for, and what its row is called.
    fn switch_of(&self, call: &Call) -> Option<(&'static str, String)> {
        let (hub, _) = pages::deed(call.action)?;
        pages::of(hub).iter().flat_map(|section| section.items).find_map(|item| {
            let Item::List(list) = item else { return None };
            list.entries(self).iter().find_map(|entry| {
                let (what, _, flips) = entry.switch.as_ref()?;
                // It shows what was asked for last, before its row has been read again.
                let ahead = || self.metrics.asked(flips) == Some(flips) && flips.opposite() == *call;
                (flips == call || ahead()).then(|| (*what, entry.title.clone()))
            })
        })
    }

    /// Counts a problem no more, or again.
    pub fn ignore(&mut self, problem: &str) {
        if let Err(reason) = self.prefs.toggle_ignored(problem) {
            eprintln!("atmos: what is ignored was not saved: {reason}");
        }
    }

    /// Puts the displays somewhere else.
    pub fn arrange(&mut self, from: Vec<Screen>, to: Vec<Screen>) {
        let call = arrange::ask(&to);
        self.metrics.run(&call);
        self.arranged = Some(Arranged { key: call.key(), from, to });
    }

    /// Forgets where displays were moved to once they are there. It may be taken back. Says whether
    /// that changed anything.
    pub fn settle_arrangement(&mut self) -> bool {
        let there = self.arranged.as_ref().is_some_and(|a| {
            self.metrics.work(&a.key) != Some(&Work::Busy)
                && a.from != arrange::screens(&self.metrics.table::<DisplaysConnectedRow>())
        });
        if there {
            self.arranged = None;
        }
        there
    }
}
