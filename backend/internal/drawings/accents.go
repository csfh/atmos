package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Swatches are colors to choose from.
type Swatches struct {
	Setting string `json:"setting"`
	Label   string `json:"label"`
	Hint    string `json:"hint"`
	Reading bool   `json:"reading,omitempty"`
	// None is why there is nothing to choose.
	None   string   `json:"none,omitempty"`
	Colors []Swatch `json:"colors"`
}

// Swatch is one of them.
type Swatch struct {
	Name  string    `json:"name"`
	Value string    `json:"value"`
	Color string    `json:"color"`
	On    bool      `json:"on,omitempty"`
	Does  view.Call `json:"does"`
}

// accents are those of GNOME, which apps draw in these.
var accents = [][2]string{
	{"blue", "#3584e4"},
	{"teal", "#2190a4"},
	{"green", "#3a944a"},
	{"yellow", "#c88800"},
	{"orange", "#ed5b00"},
	{"red", "#e62d42"},
	{"pink", "#d56199"},
	{"purple", "#9141ac"},
	{"slate", "#6f8396"},
}

// Accents are the colors that apps can have.
func Accents(m machine.Machine) any {
	const setting = "appearance.accent"
	out := Swatches{Setting: setting, Label: "Accent color", Hint: "Used by GTK apps, but not by Atmos."}
	now, known := m.Text(setting)
	switch {
	case pending(m, setting):
		out.Reading = true
		return out
	case !known:
		out.None = words.Remark(m.Reading(setting))
		return out
	}
	for _, accent := range accents {
		value, color := accent[0], accent[1]
		out.Colors = append(out.Colors, Swatch{
			Name: words.Option(setting, value), Value: value, Color: color, On: value == now, Does: view.Set(setting, value),
		})
	}
	return out
}
