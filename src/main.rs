use atmos::prefs::Prefs;
use atmos::{APP_ID, AppState, Hub, cli, live, ui, view};
use rune::AppSpec;

fn init() -> AppState {
    let mut state = AppState::remembering(Prefs::load());
    if let Some(arg) = std::env::args().nth(1)
        && let Some(hub) = Hub::from_slug(&arg)
    {
        state.active_hub = hub;
    }
    state
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    rune::set_app_id(APP_ID);
    rune::run(AppSpec {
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
}
