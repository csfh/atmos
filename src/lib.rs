/// `println!` that carries on when nobody reads any more, as in `atmos install | head -1`.
macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($text)*);
    }};
}

pub mod arrange;
pub mod cli;
mod hub;
mod install;
pub mod live;
pub mod metrics;
pub mod pages;
mod paths;
pub mod picture;
pub mod prefs;
mod reset;
pub mod scale;
mod service;
pub mod state;
pub mod theme;
pub mod ui;

pub use hub::{Hub, NavGroup};
pub use paths::APP_ID;
pub use state::AppState;
pub use ui::view;
