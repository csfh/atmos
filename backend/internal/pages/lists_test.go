package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/rows"
)

// The lists that know about pages. The others are in package rows.
func TestListsShowWhatTheyDid(t *testing.T) {
	shown, m := map[string]string{}, machinetest.MadeUp()
	for name, list := range map[string]func(machine.Machine) []view.Entry{
		"list atmos.changes":        changesMade,
		"list atmos.reset_plan":     resetPlan,
		"list diagnostics.problems": problems,
	} {
		all := list(m)
		rows.Finish(all)
		shown[name] = machinetest.Describe(all)
	}
	machinetest.Same(t, "testdata/rows.txt", shown)
}
