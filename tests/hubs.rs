use atmos::{AppState, Hub, view};

#[test]
fn all_hubs_render_headless() {
    for &hub in Hub::ALL {
        let state = AppState { active_hub: hub, ..AppState::default() };
        let mut rt = rune::Runtime::new(state, view, (1040.0, 720.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("atmos-window").is_some(), "missing window for {hub:?}");
        assert!(rt.find("sidebar").is_some(), "missing sidebar for {hub:?}");
        assert!(rt.find("content").is_some(), "missing content for {hub:?}");
    }
}

#[test]
fn slug_parsing_handles_nested_routes() {
    assert_eq!(Hub::from_slug("home"), Some(Hub::Home));
    assert_eq!(Hub::from_slug("appearance"), Some(Hub::Appearance));
    assert_eq!(Hub::from_slug("windows/bindings"), Some(Hub::Windows));
    assert_eq!(Hub::from_slug("network/wifi"), Some(Hub::Network));
    assert_eq!(Hub::from_slug("unknown-hub"), None);
}
