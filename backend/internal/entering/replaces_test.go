package entering

import (
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// A long path is told by its start only, and a name that isn't there replaces nothing.
func TestAVariableWithALongValueIsToldByItsStart(t *testing.T) {
	m := machinetest.Table(machinetest.MadeUp(), "environment.variables", metric.Row{
		"name": "LIBRARIES", "value": strings.Repeat("/usr/lib/one-of-many:", 10), "mine": true, "secret": false,
	})
	ask := Ask{
		Dialog: dialog("Add a variable", view.Field{Name: "name", Label: "Name"}),
		Does:   view.Run("environment.set", nil),
		Typed:  map[string]string{"name": "LIBRARIES"},
	}
	got := replacing(m, ask)
	if !strings.HasPrefix(got, "This replaces the current value, “/usr/lib/one-of-many:") || !strings.HasSuffix(got, "…”.") {
		t.Errorf("a long value says %q", got)
	}
	ask.Typed["name"] = "NOTHING"
	if got := replacing(m, ask); got != "" {
		t.Errorf("a new name replaces %q", got)
	}
}
