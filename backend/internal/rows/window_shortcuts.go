package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// WindowShortcut is a shortcut that works anywhere in the window. The window goes by what is said of it here.
type WindowShortcut struct {
	ID, Keys, Does string
}

// WindowShortcuts are all of them, in the order in which they are listed.
var WindowShortcuts = []WindowShortcut{
	{"search", "/", "Search settings"},
	{"search_list", "Ctrl + F", "Search the list on the page"},
	{"next_page", "Ctrl + J", "Next page"},
	{"previous_page", "Ctrl + K", "Previous page"},
	{"back", "Alt + Left", "Back"},
	{"forward", "Alt + Right", "Forward"},
	{"sidebar", "Ctrl + B", "Collapse or expand the sidebar"},
	{"favorite", "Ctrl + D", "Add or remove a favorite page"},
	{"shortcuts", "Ctrl + /", "Show keyboard shortcuts"},
	{"keep", "Ctrl + Enter", "Keep a change that needs confirming"},
	{"undo", "Ctrl + Z", "Undo the last change"},
	{"redo", "Ctrl + Shift + Z", "Redo the last change"},
}

// InWindow are those, and what else can be done with keys there, which depends on what has the focus.
func InWindow(machine.Machine) []view.Entry {
	out := make([]view.Entry, 0, len(WindowShortcuts)+5)
	for _, one := range WindowShortcuts {
		out = append(out, view.Entry{Key: one.Keys, Title: one.Does, Keys: []string{one.Keys}})
	}
	return append(out,
		view.Entry{Key: "Alt + Up", Title: "Move a favorite page or a dock app", Keys: []string{"Alt + Up", "Alt + Down"}},
		view.Entry{Key: "Shift + Left", Title: "Move ten steps on a slider or chart", Keys: []string{"Shift + Left", "Shift + Right"}},
		view.Entry{Key: "Enter", Title: "Type a value on a slider", Keys: []string{"Enter"}},
		view.Entry{Key: "Shift + F10", Title: "Open the right-click menu", Keys: []string{"Shift + F10", "Menu"}},
		view.Entry{Key: "Esc", Title: "Close, or clear the search", Keys: []string{"Esc"}},
	)
}
