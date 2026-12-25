//! The apps in the dock.

use crate::hub::Hub;
use crate::metrics::{Action, AppsInstalledRow, Call, DockPinnedRow};
use crate::state::AppState;

impl AppState {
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
    pub(super) fn pin(&mut self, call: &Call) {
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
}
