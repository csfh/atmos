//! Menus of the right mouse button, and the clipboard.

mod copying;
mod done;
mod fields;
mod menus;

use crate::{app, machine, plain, settle};
use atmos::{AppState, Hub};
use rune::Runtime;
use rune::clipboard::{MemoryClipboard, memory};

fn right_click(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    settle(rt);
}

/// A window with a clipboard of its own.
fn window(hub: Hub, size: (f32, f32)) -> (Runtime<AppState>, MemoryClipboard) {
    let mut rt = app(machine(hub), size);
    rt.on_key = Some(atmos::ui::on_key);
    rt.poll = Some(atmos::live::poll);
    let clipboard = memory();
    rt.use_clipboard(&clipboard);
    (rt, clipboard)
}

fn held(clipboard: &MemoryClipboard) -> String {
    clipboard.text().map(|text| text.to_string()).unwrap_or_default()
}

/// What the menu offers, and whether each can be done.
fn offered(rt: &Runtime<AppState>) -> Vec<(String, bool)> {
    let items = rt.elements().into_iter().filter(|e| e.path.contains("/edit-menu/") && e.role == "menuitem");
    items.map(|e| (plain(&e.label.unwrap_or_default()), e.opacity > 0.9)).collect()
}

fn can(rt: &Runtime<AppState>) -> Vec<String> {
    offered(rt).into_iter().filter(|(_, can)| *can).map(|(name, _)| name).collect()
}
