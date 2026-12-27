//! The window, from when it opens until it is closed. What it shows and sets of the system goes through the socket of
//! atmosd. What it needs only to be a good window it reads by itself.
//! What has to be there before it, and what comes after, is for the command that opens it.

use std::sync::OnceLock;

use rune::{App, AppHandle, AppSpec};

use crate::alarm::Alarm;
use crate::desktop::Following;
use crate::memory::Memory;
use crate::state::{AppState, Goal};
use crate::{APP_ID, Hub, live, paths, theme, ui};

/// The page to open anew on. The window says so as it closes, and [`open`] hands it on.
static ANEW: OnceLock<Hub> = OnceLock::new();

/// The state of a window that is about to open.
fn init() -> AppState {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut state = AppState::default();
    match Goal::asked_for(&args) {
        Some(Goal::Page(hub)) => state.active_hub = hub,
        Some(Goal::Search(words)) => state.look_for(&words),
        None => {}
    }
    state
}

/// Opens the window for what this program was started for. `reached` gets what others reach it with. Once it is closed
/// this returns the page that it is to be opened on anew, if somebody asked for that.
pub fn open(reached: impl FnOnce(AppHandle<AppState>)) -> Result<Option<Hub>, String> {
    rune::set_app_id(APP_ID);
    let app = App::new(AppSpec {
        min_size: Some((560.0, 420.0)),
        families: theme::FAMILIES,
        setup: Some(|s: &mut AppState, waker| {
            s.alarm = Alarm::new(waker.clone());
            s.following = Following::start(waker.clone());
            s.memory = Memory::read(paths::state().map(|folder| folder.join("window.json")));
            s.feed.connect(waker);
            live::begin(s);
        }),
        poll: Some(live::poll),
        on_key: Some(ui::on_key),
        ..AppSpec::new("Atmos", (1040.0, 720.0), init, ui::view)
    })
    .on_close(|s, _| {
        if let Some(page) = s.anew {
            let _ = ANEW.set(page);
        }
    });
    reached(app.handle());
    app.try_run()?;
    Ok(ANEW.get().copied())
}
