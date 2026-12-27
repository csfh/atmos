package pages

import (
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// What Atmos shows or sets of the system goes through atmosd. What a window needs only to be a good window, such as the
// colors of the theme and the size of its text, it reads by itself. So nothing of that is around the pages: whatever is
// added there has to be added here as well, with what it is.
var (
	aroundPages = map[string]string{
		"apps.installed":        "system: the names of apps in the changes that can be undone",
		"diagnostics.problems":  "system: how many pages need attention",
		"history.collecting":    "setting: the switch beside the service",
		"atmos.changes":         "Atmos: what can be undone, made again and kept",
		"atmos.chart_span":      "setting of Atmos",
		"atmos.compact_sidebar": "setting of Atmos",
		"atmos.favorites":       "setting of Atmos",
		"atmos.list_orders":     "setting of Atmos",
	}
	partsOfAFrame = map[string]string{
		"attention": "system: diagnostics.problems",
		"undo":      "Atmos: the change to undo next",
		"redo":      "Atmos: the change to make again next",
		"trials":    "Atmos: changes that are undone unless somebody keeps them",
		"favorites": "setting of Atmos",
		"kept":      "settings of Atmos",
		"service":   "Atmos: how atmosd is, with the switch of history.collecting",
	}
	partsOfKept = map[string]string{
		"compact": "atmos.compact_sidebar",
		"span":    "atmos.chart_span",
		"orders":  "atmos.list_orders",
	}
)

func TestNothingAroundThePagesIsOnlyForDrawingTheWindow(t *testing.T) {
	for _, name := range Around {
		if aroundPages[name] == "" {
			t.Errorf("a frame is made from %s: if only the window needs that, it is to read it by itself", name)
		}
	}
	for of, known := range map[reflect.Type]map[string]string{
		reflect.TypeFor[view.Frame](): partsOfAFrame,
		reflect.TypeFor[view.Kept]():  partsOfKept,
	} {
		if of.NumField() != len(known) {
			t.Errorf("%s has %d parts, of which %d are known", of, of.NumField(), len(known))
		}
		for i := range of.NumField() {
			name, _, _ := strings.Cut(of.Field(i).Tag.Get("json"), ",")
			if known[name] == "" {
				t.Errorf("%s has %q: if only the window needs that, it is to read it by itself", of, name)
			}
		}
	}
}

// A frame says nothing that isn't in Around, or a window would be told of it late, and nobody would see it above.
func TestAFrameIsMadeFromNothingElse(t *testing.T) {
	made := machinetest.MadeUp()
	only := machine.Machine{Home: made.Home, Readings: map[string]metric.Reading{}}
	for _, name := range Around {
		only.Readings[name] = made.Reading(name)
	}
	only.Missed = func(name string) {
		if !slices.Contains(Around, name) {
			t.Errorf("it is also made from %s", name)
		}
	}
	if !reflect.DeepEqual(Frame(only), Frame(made)) {
		t.Error("it is another with only what it is said to be made from")
	}
}
