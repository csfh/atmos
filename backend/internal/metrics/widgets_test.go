package metrics

import (
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The shell forgets where a widget was and how it was set. It is back with both all the same.
func TestAWidgetComesBackAsItWas(t *testing.T) {
	root := machine(t, "before")
	host := func() *metric.Host { return metric.NewHost(root, time.Now()) }
	config := root + host().Home(shellConfig)
	bar := func(layout string) {
		t.Helper()
		if err := os.WriteFile(config, []byte(`{"bar": {"layout": `+layout+`}}`), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	turn := func(id string, on bool) string {
		t.Helper()
		h := host()
		before := len(strings.Join(h.Did(), "\n"))
		if _, err := h.Act("bar.set_widget", map[string]any{"id": id, "on": on}); err != nil {
			t.Fatal(id, err)
		}
		return strings.Trim(strings.Join(h.Did(), "\n")[before:], "\n")
	}
	kept := func() bool { return host().Exists(host().Home(widgetsFile)) }

	bar(`{"left": ["omarchy.menu", {"id": "omarchy.media", "size": 12, "cities": [{"name": "Århus"}]}, "omarchy.clock"]}`)
	if did := turn("omarchy.media", true); did != "" || kept() {
		t.Errorf("one that is on was turned on: %q", did)
	}
	if did := turn("omarchy.media", false); did != "omarchy-plugin-disable omarchy.media" || !kept() {
		t.Errorf("%q", did)
	}
	bar(`{"left": ["omarchy.menu", "omarchy.clock"]}`)
	if did := turn("omarchy.media", false); did != "" || !kept() {
		t.Errorf("one that is off was turned off: %q", did)
	}
	want := `omarchy-plugin-enable omarchy.media --section left --index 1
omarchy-bar set omarchy.media cities [{"name":"Århus"}] --json
omarchy-bar set omarchy.media size 12 --json`
	if did := turn("omarchy.media", true); did != want || kept() {
		t.Errorf("%q, not %q", did, want)
	}

	// A copy stands for what it was made from. The shell moves the settings between the two.
	names := func() string {
		rows, err := widgets(host())
		if err != nil {
			t.Fatal(err)
		}
		var out []string
		for _, r := range rows {
			on := " off"
			if r["on"] == true {
				on = " on"
			}
			out = append(out, r["name"].(string)+on)
		}
		return strings.Join(out, ", ")
	}
	bar(`{"tray": ["omarchy.media"], "right": ["omarchy.spacer", "omarchy.clock"]}`)
	rows, err := widgets(host())
	if err != nil {
		t.Fatal(err)
	}
	for _, r := range rows {
		want := map[any]string{"omarchy.media": "tray 0", "omarchy.clock": "right 1"}[r["id"]]
		if got := fmt.Sprint(r["section"], " ", r["at"]); got != want && (r["on"] == true || got != " 0") {
			t.Errorf("%v is at %q, not %q", r["id"], got, want)
		}
	}
	bar(`{"left": [{"id": "user.workspaces", "count": 5}]}`)
	if got := names(); got != "Clock off, Media off, My Workspaces on" {
		t.Error(got)
	}
	if did := turn("user.workspaces", false); did != "omarchy-plugin-disable user.workspaces" || kept() {
		t.Errorf("%q", did)
	}
	bar(`{"left": [{"id": "omarchy.workspaces", "count": 5}]}`)
	if got := names(); got != "Clock off, Media off, My Workspaces off, Workspaces on" {
		t.Error(got)
	}
	if did := turn("user.workspaces", true); did != "omarchy-plugin-enable user.workspaces" {
		t.Errorf("%q", did)
	}
}
