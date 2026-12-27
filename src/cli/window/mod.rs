//! `atmos`, and `atmos sound`: opening the window. The window itself talks to atmosd and to nothing else, so what has to
//! be there before it is seen to here, and so is what comes after it.

mod anew;
mod asked;
mod font;
mod listener;
pub mod single;
mod unopened;

use super::Atmosd;
use crate::window;
use anew::become_new;
use single::Start;
use unopened::unopened;

pub use asked::Asked;
pub use font::code_font;
pub use listener::Listener;

/// Opens the window for what is in `args`, unless there is one that can be shown instead, and returns once it was
/// closed.
pub fn open(args: &[String]) -> Result<(), String> {
    let start = single::start(args);
    if matches!(start, Start::Shown) {
        return Ok(());
    }
    // Without atmosd the window says so, and goes on as soon as there is one.
    if let Err(why) = super::service::wake() {
        eprintln!("atmos: {why}");
    }
    let code = Atmosd::connect().and_then(|mut atmosd| code_font(&mut atmosd));
    let anew = window::open(code, |window| {
        let Start::First(listener) = start else { return };
        listener.serve(move |asked, done| {
            window.update(move |s, _| {
                s.goal = asked.goal;
                done();
            });
            window.activate(asked.token);
            // A token can be from long ago, as in a terminal that was started with one. This asks without.
            window.focus();
        });
    });
    match anew.map_err(|error| unopened(&error))? {
        Some(page) => Err(format!("can't start anew: {}", become_new(page, args))),
        None => Ok(()),
    }
}
