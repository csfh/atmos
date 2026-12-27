package rustgen

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

// shortcutsSource is every shortcut that works anywhere in the window, by the keys that its page says.
func shortcutsSource() string {
	var f file
	f.put("//! The shortcuts that work anywhere in the window.")
	f.put("")
	f.put("// Generated from backend/internal/rows/window_shortcuts.go by `just build`. Do not edit.")
	f.put("")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, Debug)]")
	f.put("pub enum Shortcut {")
	for _, one := range rows.WindowShortcuts {
		f.put("    /// %s.", one.Does)
		f.put("    %s,", camel(one.ID))
	}
	f.put("}")
	f.put("")
	f.put("impl Shortcut {")
	f.put("    pub const ALL: &'static [Shortcut] = &[")
	for _, one := range rows.WindowShortcuts {
		f.put("        Shortcut::%s,", camel(one.ID))
	}
	f.put("    ];")
	f.put("")
	f.put("    /// Its keys, as they are told: %q.", rows.WindowShortcuts[4].Keys)
	f.put("    pub fn keys(self) -> &'static str {")
	f.put("        match self {")
	for _, one := range rows.WindowShortcuts {
		f.put("            Shortcut::%s => %q,", camel(one.ID), one.Keys)
	}
	f.put("        }")
	f.put("    }")
	f.put("}")
	return f.String()
}
