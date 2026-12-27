//! Starting Atmos.

use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::OnceLock;

use rune::{App, AppSpec};

use crate::alarm::Alarm;
use crate::single::{self, Start};
use crate::state::{AppState, Call};
use crate::{APP_ID, Hub, cli, live, paths, theme, ui};

/// The page to start anew on. The window says so as it closes, and [`start`] does it.
static ANEW: OnceLock<Hub> = OnceLock::new();

/// The state of a window that is about to open.
fn init() -> AppState {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut state = AppState::default();
    match single::call(&args) {
        Some(Call::Page(hub)) => state.active_hub = hub,
        Some(Call::Search(words)) => state.look_for(&words),
        None => {}
    }
    state
}

/// Does what the command line asks for: a command, or the window. One that is open already is shown instead of another.
/// It is here and not in `main.rs`, or all that Rune makes for [`AppState`] would be compiled there once more.
pub fn start() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    let start = single::start(&args);
    if matches!(start, Start::Shown) {
        return;
    }
    // The window only connects, and waits a moment for one that is about to be there.
    std::thread::spawn(|| {
        if let Err(why) = cli::service::wake() {
            eprintln!("atmos: {why}");
        }
    });
    rune::set_app_id(APP_ID);
    let app = App::new(AppSpec {
        min_size: Some((560.0, 420.0)),
        families: theme::FAMILIES,
        setup: Some(|s: &mut AppState, waker| {
            s.alarm = Alarm::new(waker.clone());
            s.metrics.connect(waker);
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
    if let Start::First(listener) = start {
        let window = app.handle();
        listener.serve(move |asked, done| {
            window.update(move |s, _| {
                s.called = asked.call;
                done();
            });
            window.activate(asked.token);
            // A token can be from long ago, as in a terminal that was started with one. This asks without.
            window.focus();
        });
    }
    if let Err(error) = app.try_run() {
        eprintln!("atmos: {}", cli::unopened(&error));
        std::process::exit(1);
    }
    if let Some(page) = ANEW.get() {
        eprintln!("atmos: can't start anew: {}", anew(*page));
        std::process::exit(1);
    }
}

/// Becomes the program that was put in the place of this one, or this one again, and opens its window on a page. It
/// returns only if that fails, with why.
fn anew(page: Hub) -> std::io::Error {
    let own = std::env::current_exe().ok().filter(|program| program.is_file());
    // One that was removed can still be started by what runs.
    let program = paths::replaced().or(own).unwrap_or_else(|| "/proc/self/exe".into());
    let mut command = Command::new(program);
    command.arg(page.slug());
    // One of two on purpose stays that.
    if std::env::args().any(|arg| arg == single::NEW) {
        command.arg(single::NEW);
    }
    // It was for the first start.
    command.env_remove("XDG_ACTIVATION_TOKEN").exec()
}
