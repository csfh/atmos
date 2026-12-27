//! What shows that it has the focus, where the keyboard got there without a key that Rune would show it for.

use rune::Cx;

use crate::state::{AppState, Overlay, Ringed};
use crate::ui::focus::first_control;
use crate::ui::{kit, overlay};

/// Its key, in short.
pub(super) fn ringed(s: &AppState, cx: &Cx<AppState>) -> Option<u64> {
    let ringed = s.arrival.ringed.as_ref()?;
    match (&s.overlay, ringed) {
        // What a dialog or a menu was opened with gets the focus back from it. Meanwhile a dialog that only
        // asks has it on its first button, and fields and options show that by themselves.
        (Some(Overlay::Menu(_)), _) => None,
        (Some(Overlay::Dialog(dialog)), _) => dialog.asks.fields.is_empty().then(|| kit::named(overlay::CANCEL)),
        (None, Ringed::Control(key)) => Some(kit::named(key)),
        (None, Ringed::In(row, _)) => {
            let shown = |key: &str| cx.layout_with(key, |_| ()).is_some();
            first_control(s, row, shown).map(|key| kit::named(&key))
        }
    }
}
