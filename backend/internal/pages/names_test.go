package pages

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Whatever a page names is there, or it would never show anything, or never do it.
func TestPagesOnlyNameWhatThereIs(t *testing.T) {
	m := machinetest.MadeUp()
	for _, page := range All {
		if again, ok := Named(page.Slug); !ok || again.Label != page.Label {
			t.Errorf("there are two of %s", page.Slug)
		}
		for _, name := range page.Metrics() {
			if _, ok := metric.Named(name); !ok {
				t.Errorf("%s: there is no metric %s", page.Slug, name)
			}
		}
		for _, section := range page.Show(m).Sections {
			for _, item := range section.Items {
				for _, call := range calls(item) {
					if !exists(call) {
						t.Errorf("%s: there is no %s", page.Slug, call)
					}
				}
			}
		}
	}
}

// A rule for a setting that there isn't would never apply.
func TestSettingsOnlyWaitForWhatThereIs(t *testing.T) {
	for setting, waits := range toggles {
		for _, name := range []string{setting, waits.other} {
			if _, ok := metric.Named(name); !ok {
				t.Errorf("there is no setting %s", name)
			}
		}
	}
}

// Each page is made of all that it follows and nothing else, or a part of it would never change.
func TestPagesFollowAllThatTheyShow(t *testing.T) {
	for _, page := range All {
		follows, left := page.Metrics(), machinetest.MadeUp()
		for name := range left.Readings {
			if !slices.Contains(follows, name) {
				delete(left.Readings, name)
			}
		}
		missed := map[string]bool{}
		left.Missed = func(name string) { missed[name] = true }
		page.Show(left)
		for name := range missed {
			if !slices.Contains(follows, name) {
				t.Errorf("%s doesn't follow %s", page.Slug, name)
			}
		}
	}
}

func TestEachItemHasAKeyOfItsOwn(t *testing.T) {
	for _, page := range All {
		had := map[string]bool{}
		for item := range page.items {
			if had[item.key()] {
				t.Errorf("%s has two of %s", page.Slug, item.key())
			}
			had[item.key()] = true
		}
	}
}

func exists(call view.Call) bool {
	switch call.Op {
	case "metrics.set":
		of, ok := metric.Named(call.Name)
		return ok && of.Write != nil
	case "actions.run":
		return slices.ContainsFunc(metric.Actions(), func(a metric.Action) bool { return a.Name == call.Name })
	}
	return call.Op != ""
}

// calls are all that an item can ask for.
func calls(item view.Item) []view.Call {
	var all []view.Call
	press := func(buttons []view.Button) {
		for _, b := range buttons {
			if b.Does != nil {
				all = append(all, *b.Does)
			}
		}
	}
	one := func(flips *view.Switch, slide *view.Slide, picks ...view.Pick) {
		if flips != nil {
			all = append(all, flips.Turns, flips.Back)
		}
		if slide != nil {
			all = append(all, slide.Does)
		}
		for _, pick := range picks {
			all = append(all, pick.Does)
		}
	}
	press(item.Buttons)
	one(item.Switch, item.Slide)
	if item.Pick != nil {
		one(nil, nil, *item.Pick)
	}
	for _, e := range item.Rows {
		press(e.Buttons)
		press(e.Asides)
		one(e.Switch, e.Slide, e.Picks...)
	}
	return all
}
