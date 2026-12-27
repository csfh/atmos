package entering

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/view"
)

// Keys that a change is made to are not taken by what they were.
func TestKeysThatAreTakenAreNotTheCallsOwn(t *testing.T) {
	m := machinetest.MadeUp()
	ask := Ask{
		Dialog: dialog("Change the sequence", view.Field{Name: "keys", Label: "Keys"}),
		Does:   view.Run("input.change_compose", view.Args{"was": "m s"}, "m s"),
		Typed:  map[string]string{"keys": "m s"},
	}
	if got := takenKeys(m, ask); got != "" {
		t.Errorf("its own keys are taken by %q", got)
	}
	ask.Typed["keys"] = "Space n"
	if got := takenKeys(m, ask); got != "The keys Space n already type Ann." {
		t.Errorf("Space n says %q", got)
	}
	ask.Typed["keys"] = "m"
	if got := takenKeys(m, ask); got != "" {
		t.Errorf("one key alone says %q", got)
	}
}
