package metrics

import (
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// All that a file or a profile changes is put back at once, and nothing else is changed by that.
func TestSettingsArePutBack(t *testing.T) {
	root := machine(t, "before")
	now := func() map[string]any { return settingsNow(metric.NewHost(root, time.Now())) }
	file := filepath.Join(root, "data", "other.md")
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	text := omafileStart + `{"bar.height": 41, "idle.lock": 1200, "idle.dim": 60}` + omafileEnd
	if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	was := now()
	e := metric.NewEngine(metric.All(), root, nil)
	if done, err := e.Do("omafile.use", args{"file": "/data/other.md", "check": true}); err != nil || done.Change != nil || !slices.Contains(done.Would, "bar.height") {
		t.Fatalf("only looking: %v, %v", done, err)
	}
	done, err := e.Do("omafile.use", args{"file": "/data/other.md", "check": false})
	if err != nil || done.Said != "3 settings changed." || fmt.Sprint(done.Change["settings"]) != "[bar.height idle.dim idle.lock]" {
		t.Fatalf("%v, %v", done, err)
	}
	// What somebody changes since stays.
	if _, err := e.Set("bar.width", 44.0); err != nil {
		t.Fatal(err)
	}
	was["bar.width"] = 44.0
	if done, err := e.Undo(done.Change["id"].(string)); err != nil || done.Said != "" {
		t.Fatalf("%v, %v", done, err)
	}
	if is := now(); !maps.Equal(is, was) {
		for name := range was {
			if is[name] != was[name] {
				t.Errorf("%s is %v, not %v", name, is[name], was[name])
			}
		}
	}
}

// Undoing a change of a setting gives it the value that was read before. Each takes that, also one that nobody could
// choose, such as a volume of 125 %.
func TestEverySettingCanBePutBack(t *testing.T) {
	put := 0
	for _, c := range tried(t) {
		if c.Set == "" {
			continue
		}
		h := metric.NewHost(machine(t, "before", "given"), time.Now())
		was, err := h.Value(c.Set)
		if err != nil || h.Change(c.Set, c.To) != nil {
			continue // it isn't there, or that is no value for it
		}
		put++
		before := h.Did()
		if err := h.PutBack(metric.Left{Back: metric.Step{Name: c.Set, Value: was}}); err != nil {
			t.Errorf("%s can't be %v again: %v", c.Set, was, err)
		}
		// Commands do nothing on a made-up machine.
		if now, err := h.Value(c.Set); now != was && slices.Equal(h.Did(), before) {
			t.Errorf("%s is %v, not %v: %v", c.Set, now, was, err)
		}
	}
	if put < 150 {
		t.Errorf("only %d were put back", put)
	}
}
