use atmos::prefs::Prefs;
use atmos::single::{self, Start};
use atmos::state::Call;
use atmos::{APP_ID, AppState, cli, live, ui, view};
use rune::{App, AppSpec};

fn init() -> AppState {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut state = AppState::remembering(Prefs::load());
    match single::call(&args) {
        Some(Call::Page(hub)) => state.active_hub = hub,
        Some(Call::Search(words)) => state.look_for(&words),
        None => {}
    }
    state
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    let start = single::start(&args);
    if matches!(start, Start::Shown) {
        return;
    }
    rune::set_app_id(APP_ID);
    let app = App::new(AppSpec {
        min_size: Some((560.0, 420.0)),
        families: atmos::theme::FAMILIES,
        setup: Some(|s: &mut AppState, waker| {
            s.alarm = atmos::alarm::Alarm::new(waker.clone());
            s.pictures.get_mut().wake = waker.clone();
            s.metrics.connect(waker);
        }),
        poll: Some(live::poll),
        on_key: Some(ui::on_key),
        ..AppSpec::new("Atmos", (1040.0, 720.0), init, view)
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
}
