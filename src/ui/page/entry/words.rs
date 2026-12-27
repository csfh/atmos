//! What stands below the name of an entry, as far as there is room for it.

use rune::tok::space;

use super::Line;
use super::beside::AMOUNT;
use crate::theme::type_;
use crate::ui::kit::{ICON, ICON_GAP, change_within, code_within, folder_within, parts_within, passage};

impl Line<'_> {
    /// The words to show, and what of them is read letter by letter.
    pub(super) fn words(&self, icon: bool) -> (String, &str) {
        let (entry, typed, detail) = (self.entry, self.beside.typed, &*self.detail);
        let code: &str = if !detail.is_empty() && entry.copies == detail { detail } else { &entry.code };
        let (shown, room) = self.within(code, icon);
        // What is searched for has to be seen.
        let Some(room) = room.filter(|_| !typed.trim().is_empty()) else { return (shown, code) };
        let font = if code == detail { type_::CODE } else { type_::HINT };
        // What is still too long is cut off somewhere.
        let whole = |words, font| if rune::text::advance(words, font) <= room { words } else { "" };
        let seen = [whole(self.title, type_::STRONG), &entry.value, whole(&shown, font)];
        let found = passage(detail, &seen, typed, room, font);
        (found.unwrap_or(shown), code)
    }

    /// What there is room for beside the control, and how much room that is, if it is known.
    fn within(&self, code: &str, icon: bool) -> (String, Option<f32>) {
        let (u, entry, beside, parts) = (self.u, self.entry, self.beside, &*self.entry.detail);
        // What is beside it is as wide as it says.
        let bar = entry.level.zip(u.level_width(beside.after())).filter(|_| entry.buttons.is_empty());
        let value = rune::text::advance(&entry.value, type_::VALUE).ceil();
        let marked = if icon { ICON + ICON_GAP } else { 0.0 };
        if let Some((_, width)) = bar {
            let room = u.name_beside(value + space::S2 + width + beside.after());
            return (parts_within(parts, room), Some(room));
        }
        if !entry.exact.is_empty() {
            let room = u.name_beside(marked + value + (beside.buttons - space::S2).max(0.0));
            let went = entry.went.as_ref();
            return (
                went.map_or_else(|| parts_within(parts, room), |went| change_within(parts, went, room)),
                Some(room),
            );
        }
        if entry.placed {
            // Its share changes all the time, and the folder isn't to change with that.
            let share = rune::text::advance("100.0%", type_::VALUE).max(value);
            let room = u.name_beside(ICON + ICON_GAP + share + 2.0 * space::S2 + AMOUNT + beside.buttons);
            return (folder_within(parts, room), Some(room));
        }
        if entry.keys.is_empty() && entry.picks.is_empty() {
            let room = u.name_beside(marked + beside.taken_by(entry, &beside.value_of(u, entry)));
            return (code_within(parts, code, room), Some(room));
        }
        (self.detail.clone(), None)
    }
}
