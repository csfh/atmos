/// `println!` that carries on when nobody reads any more, as in `atmos install | head -1`.
macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($text)*);
    }};
}

pub mod alarm;
pub mod arrange;
pub mod cli;
mod hub;
pub mod live;
pub mod memory;
pub mod metrics;
pub mod pages;
mod paths;
mod phrases;
pub mod scale;
pub mod state;
pub mod theme;
pub mod ui;
mod window;

pub use hub::{Hub, NavGroup};
pub use paths::APP_ID;
pub use state::AppState;
pub use ui::view;

#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;
