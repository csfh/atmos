//! Changes: making them, keeping them, and taking them back.

mod displays;
mod dock;
mod items;
mod undo;

pub use displays::Arranged;

use super::AppState;
use crate::metrics::{Action, AtmosChangesRow, Call, Metric, Value, WorkspacesRulesRow};
use crate::pages::{self, Item, Pick, capital};

impl AppState {
    /// Flips the switch of a row, by what it is for and what the row is called.
    pub fn flip(&mut self, call: &Call, what: &str, of: &str) {
        let end = |call: Call, on: bool| {
            let state = if on { "on" } else { "off" };
            let said = match what {
                "" => format!("{} is {state} again", capital(of)),
                what => format!("“{what}” is {state} again for {of}"),
            };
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
            let what = if pick.label.is_empty() { capital(of) } else { format!("{} of {of}", pick.label) };
            ((pick.choose)(value), format!("{what} is back to {name}"))
        };
        self.change_row(of, end(&pick.now), end(value));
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
}
