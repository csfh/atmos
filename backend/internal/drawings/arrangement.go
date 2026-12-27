package drawings

import (
	"github.com/csfh/atmos/backend/internal/arrange"
	"github.com/csfh/atmos/backend/internal/machine"
)

// Ground is where the displays stand, to be moved to where they are on a desk.
type Ground struct {
	Reading  bool     `json:"reading,omitempty"`
	Hint     string   `json:"hint"`
	Displays []Placed `json:"displays"`
	// Reach is how far it is from the middle of them, across and down, to where any of them may go.
	Reach arrange.Point `json:"reach"`
}

// Placed is a display and where it is.
type Placed struct {
	arrange.Screen
	Called string `json:"called"`
}

// Arrangement is how the displays stand. One alone has nothing to be beside, and there is nothing to draw then.
func Arrangement(m machine.Machine) any {
	const table = "displays.connected"
	out := Ground{Hint: "Drag the displays to match how they stand on your desk.", Reading: pending(m, table)}
	var all []arrange.Screen
	for _, d := range m.Rows(table) {
		at := func(name string) int { return int(d.Number(name)) }
		s := arrange.Screen{Name: d.Text("name"), X: at("x"), Y: at("y"), W: at("width"), H: at("height")}
		if s.W > 0 && s.H > 0 {
			all, out.Displays = append(all, s), append(out.Displays, Placed{s, d.Text("called")})
		}
	}
	if len(all) < 2 {
		out.Displays = nil
	}
	out.Reach = arrange.Reach(all)
	return out
}
