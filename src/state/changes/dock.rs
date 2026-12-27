//! The apps in the dock.

use crate::metrics::{Action, AppsInstalledRow, Call, DockPinnedRow};
use crate::phrases::moved_to;
use crate::state::AppState;

impl AppState {
    /// The apps in the dock, in the order that was asked for last.
    pub fn docked(&self) -> Vec<String> {
        let mut all: Vec<_> = self.metrics.table::<DockPinnedRow>().into_iter().map(|r| r.id).collect();
        for call in self.metrics.all_asked() {
            let (Action::DockMove, [(_, id), (_, at)]) = (call.action, &call.args[..]) else { continue };
            let Some((id, at)) = id.as_str().zip(at.as_u64()) else { continue };
            all.retain(|other| other != id);
            all.insert((at as usize).min(all.len()), id.into());
        }
        all
    }

    /// Has an app of the dock go `to` another place among them.
    pub fn move_app(&mut self, id: &str, to: usize) {
        let all = self.docked();
        if to >= all.len() || all.iter().position(|other| other == id).is_none_or(|at| at == to) {
            return;
        }
        self.hand.moved_app = Some((id.into(), moved_to(&self.app_name(id), to + 1, all.len())));
        self.run(&Call::new(Action::DockMove).with("id", id).with("at", to));
    }

    pub(super) fn app_name(&self, id: &str) -> String {
        let apps = self.metrics.table::<AppsInstalledRow>();
        apps.into_iter().find(|app| app.id == id).map_or_else(|| id.to_string(), |app| app.name)
    }
}
