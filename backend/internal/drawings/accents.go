package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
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
	None string     `json:"none,omitempty"`
	Pick *view.Pick `json:"pick,omitempty"`
	// Colors are those of its options, by their values.
	Colors map[string]string `json:"colors,omitempty"`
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
	out.Pick = &view.Pick{Label: out.Label, Now: now, Does: view.Set(setting, nil), Into: "value", Fixed: true}
	out.Colors = map[string]string{}
	for _, accent := range accents {
		value, color := accent[0], accent[1]
		out.Pick.Options = append(out.Pick.Options, metric.Option{Value: value, Label: words.Option(setting, value)})
		out.Colors[value] = color
	}
	return out
}
