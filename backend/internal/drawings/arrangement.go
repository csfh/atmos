package drawings

import (
	"github.com/csfh/atmos/backend/internal/arrange"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// displays is the table of those that are connected.
const displays = "displays.connected"

// Ground is where the displays stand, to be moved to where they are on a desk.
type Ground struct {
	Reading  bool     `json:"reading,omitempty"`
	Hint     string   `json:"hint"`
	Displays []Placed `json:"displays"`
	// Reach is how far it is from the middle of them, across and down, to where any of them may go.
	Reach arrange.Point `json:"reach"`
	// Tells is the key of the change that moving one makes, of which the drawing says how it went.
	Tells string `json:"tells"`
}

// Placed is a display and where it is.
type Placed struct {
	arrange.Screen
	Called string `json:"called"`
}

// Arrangement is how the displays stand. One alone has nothing to be beside, and there is nothing to draw then.
func Arrangement(m machine.Machine) any {
	out := Ground{Hint: "Drag the displays to match how they stand on your desk.", Reading: pending(m, displays)}
	all := standing(m)
	if len(all) > 1 {
		out.Displays = placed(m, all)
	}
	out.Reach, out.Tells = arrange.Reach(all), view.Run("displays.arrange", nil).Key
	return out
}

// standing is where the displays are.
func standing(m machine.Machine) []arrange.Screen {
	var all []arrange.Screen
	for _, d := range m.Rows(displays) {
		at := func(name string) int { return int(d.Number(name)) }
		s := arrange.Screen{Name: d.Text("name"), X: at("x"), Y: at("y"), W: at("width"), H: at("height")}
		if s.W > 0 && s.H > 0 {
			all = append(all, s)
		}
	}
	return all
}

// placed are the displays there with what people call them.
func placed(m machine.Machine, all []arrange.Screen) []Placed {
	called := map[string]string{}
	for _, d := range m.Rows(displays) {
		called[d.Text("name")] = d.Text("called")
	}
	out := make([]Placed, len(all))
	for i, s := range all {
		out[i] = Placed{s, called[s.Name]}
	}
	return out
}
