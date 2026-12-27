package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Gallery is something to choose by its looks.
type Gallery struct {
	// Setting is what is chosen, and Label what that is called.
	Setting string `json:"setting"`
	Label   string `json:"label"`
	Reading bool   `json:"reading,omitempty"`
	// None is why there is nothing to choose.
	None string `json:"none,omitempty"`
	// Above is what there is to say about the choice that was made, and Below about all of them.
	Above   string   `json:"above,omitempty"`
	Below   string   `json:"below,omitempty"`
	Choices []Choice `json:"choices"`
}

// Choice is one of a gallery.
type Choice struct {
	Key   string `json:"key"`
	Name  string `json:"name"`
	Value string `json:"value"`
	On    bool   `json:"on,omitempty"`
	// Removes is a button for what was added.
	Removes *view.Button `json:"removes,omitempty"`
	// Colors are those of a theme.
	Colors *Colors `json:"colors,omitempty"`
	// Picture is the file of a wallpaper in small.
	Picture string `json:"picture,omitempty"`
	// Icons are the files of a few of a set, and Waits is one of which they aren't known yet.
	Icons []string `json:"icons,omitempty"`
	Waits bool     `json:"waits,omitempty"`
}

// Colors are those that a theme is known by. Any may be missing.
type Colors struct {
	Dark       bool   `json:"dark"`
	Background string `json:"background,omitempty"`
	Foreground string `json:"foreground,omitempty"`
	Accent     string `json:"accent,omitempty"`
}

// none is why a gallery is empty, from the readings that it is made of.
func none(m machine.Machine, plainly string, names ...string) string {
	for _, name := range names {
		if remark := words.Remark(m.Reading(name)); remark != "" {
			return remark
		}
	}
	return plainly
}

// removes is a button that asks before it takes away something that the user has added. After says what happens to it.
func removes(what, name, after string, does view.Call) *view.Button {
	return &view.Button{Label: "Remove", Danger: true, Does: &does, Asks: &view.Dialog{
		Title: "Remove the " + what + " " + name + "?", Body: after, Button: "Remove", Danger: true,
	}}
}
