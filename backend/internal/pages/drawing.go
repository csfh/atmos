package pages

import "github.com/csfh/atmos/backend/internal/view"

// drawing is something that the window has a drawing of its own for.
type drawing string

const (
	// overview are the vitals where nothing else is said about the machine.
	overview drawing = "overview"
	vitals   drawing = "vitals"
	// wellness is whether anything needs attention.
	wellness  drawing = "wellness"
	quick     drawing = "quick"
	favorites drawing = "favorites"
	threads   drawing = "threads"
	memory    drawing = "memory"
	span      drawing = "span"
	// windows is the desktop where only its windows matter.
	windows     drawing = "windows"
	desktop     drawing = "desktop"
	themes      drawing = "themes"
	wallpapers  drawing = "wallpapers"
	iconSets    drawing = "icon-sets"
	accents     drawing = "accents"
	thisMachine drawing = "machine"
	// arrangement is how the displays sit beside each other, where there are several.
	arrangement drawing = "arrangement"
)

// choice is what is chosen in a drawing.
type choice struct{ metric, label string }

var chooses = map[drawing]choice{
	themes:     {"appearance.theme", "Theme"},
	wallpapers: {"appearance.wallpaper", "Wallpaper"},
	iconSets:   {"appearance.icons", "App icons"},
	accents:    {"appearance.accent", "Accent color"},
}

// Chooses is the metric that is chosen in a drawing, and what that is called. It is not ok for a drawing that chooses
// nothing.
func (i Item) Chooses() (metric, label string, ok bool) {
	if i.kind != view.Drawing {
		return "", "", false
	}
	c, ok := chooses[i.drawing]
	return c.metric, c.label, ok
}
