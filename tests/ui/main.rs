//! Drives the window headlessly: pages, navigation, search, and that controls ask atmosd for the
//! right thing.

mod changes;
mod charts;
mod dialogs;
mod driving;
mod editing;
mod favorites;
mod focus;
mod given;
mod layout;
mod lists;
mod look;
mod menus;
mod motion;
mod narrow;
mod overview;
mod pages;
mod readings;
mod rule;
mod search;
mod seeing;
mod service;
mod sidebar;
mod sliders;
mod toasts;
mod trials;
mod window;

#[path = "../standin/mod.rs"]
mod standin;

use standin::{Atmosd, Done, Metric, Reading, State};

use driving::*;
use given::*;
use seeing::*;
