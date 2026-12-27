/// `println!` that carries on when nobody reads any more, as in `atmos install | head -1`.
macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($text)*);
    }};
}

pub mod alarm;
pub mod cli;
pub mod desktop;
pub mod feed;
mod link;
pub mod live;
pub mod memory;
mod paths;
pub mod state;
pub mod theme;
pub mod ui;
mod window;

pub use atmos_protocol::Hub;
pub use paths::APP_ID;
pub use state::AppState;
pub use ui::view;

#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;
