package drawings

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/arrange"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// Move is how somebody moves a display among the others: By so far from its place with the pointer, or a Step to a side
// with an arrow key.
type Move struct {
	By   arrange.Point `json:"by"`
	Step arrange.Point `json:"step"`
	// Snap is how near an edge has to be to another to line up with it.
	Snap int `json:"snap"`
}

// Moved is where all of the displays are then, and what has them so. That is left out where nothing would change.
type Moved struct {
	Displays []Placed   `json:"displays"`
	Does     *view.Call `json:"does,omitempty"`
}

// Rearranged is what comes of moving this display.
func Rearranged(m machine.Machine, name string, move Move) Moved {
	all := standing(m)
	next := all
	if move.Step == (arrange.Point{}) {
		next = arrange.Moved(all, name, move.By, move.Snap)
	} else if stepped := arrange.Stepped(all, name, move.Step); stepped != nil {
		next = stepped
	}
	out := Moved{Displays: placed(m, next)}
	if !slices.Equal(next, all) {
		does := view.Run("displays.arrange", view.Args{"layout": strings.Join(arrange.Spots(next), " ")})
		out.Does = &does
	}
	return out
}
