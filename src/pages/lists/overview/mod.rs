//! What Sentinel, Monitor and Diagnostics list.

mod ports;
mod problems;
mod programs;
mod sensors;

pub use ports::ports;
pub use problems::{problems, wrong};
pub use programs::CLOSES_ALL;
pub use programs::processes;
pub use sensors::{fans, graphics_memory, temperatures};
