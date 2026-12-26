//! What Sentinel, Monitor and Diagnostics list.

mod ports;
mod problems;
mod programs;
mod sensors;

pub use ports::ports;
pub(crate) use problems::setting;
pub(in crate::pages::lists) use problems::troubled;
pub use problems::{CONFIGURATION, problems};
pub(crate) use programs::CLOSES_ALL;
pub use programs::processes;
pub use sensors::{fans, graphics_memory, temperatures};
