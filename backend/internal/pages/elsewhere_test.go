package pages

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

func TestWhatIsDoneFromAnotherPageSaysWhere(t *testing.T) {
	m := machinetest.MadeUp()
	for action, c := range map[string]struct {
		args metric.Args
		page string
		says string
	}{
		"dock.pin":          {metric.Args{"id": "firefox"}, "bar", "Firefox was added to the dock"},
		"dock.unpin":        {metric.Args{"id": "firefox"}, "bar", "Firefox was removed from the dock"},
		"keys.add_shortcut": {metric.Args{"keys": "super f9", "name": "Notes"}, "keybindings", "Super + F9 was added as a shortcut for Notes"},
	} {
		out := Ran(m, action, c.args, metric.Done{})
		if out.At == nil || out.At.Page != c.page || out.Elsewhere != c.says || out.Of != Label(c.page) {
			t.Errorf("%s says %+v at %v", action, out, out.At)
		}
	}
	if len(elsewhere) != 3 {
		t.Error("there are more to try")
	}
}

func TestAFileIsLoadedOnceItWasAskedAbout(t *testing.T) {
	out := Ran(machinetest.MadeUp(), "omafile.use", metric.Args{"file": "/a/mine.md", "check": true}, metric.Done{Would: []string{"idle.lock"}})
	next := out.Next
	if next == nil || next.Asks.Title != "Load the settings from mine.md?" || next.Does.Value.(view.Args)["check"] != false {
		t.Fatalf("it asks %+v", next)
	}
	if want := "This changes 1 setting: Lock the screen after in Idle. You can undo all of it with Ctrl + Z."; next.Asks.Body != want {
		t.Errorf("it says %q", next.Asks.Body)
	}
}

func TestAnAnswerSaysHowToTakeItBack(t *testing.T) {
	done := metric.Done{Change: metric.Row{"id": "7", "name": "atmos.favorites", "undo": true}}
	if back := Outcome(done).Back; back == nil || back.Op != "changes.undo" || back.Name != "7" {
		t.Errorf("it is taken back with %v", back)
	}
	done.Change["undo"] = false
	if back := Outcome(done).Back; back != nil {
		t.Errorf("what can't be undone is taken back with %v", back)
	}
}
