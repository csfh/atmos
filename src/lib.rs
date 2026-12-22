pub mod backend;
pub mod cli;
mod install;
pub mod live;
pub mod metrics;
mod paths;
mod reset;
mod service;
pub mod state;
pub mod theme;
pub mod ui;

pub use paths::APP_ID;
pub use state::{AppState, Hub, NavGroup};
pub use ui::view;
