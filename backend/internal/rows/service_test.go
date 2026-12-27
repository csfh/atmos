package rows

import (
	"maps"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

func TestAServiceSaysWhatItDoes(t *testing.T) {
	states := []string{"running", "dead", "not running", "exited", "start-pre", "stop-sigterm", "auto-restart"}
	want := []string{"Running", "Not running", "Not running", "Finished", "Starting", "Stopping", "Restarting"}
	for i, s := range states {
		if got := doing(s); got != want[i] {
			t.Errorf("doing(%q) = %q, want %q", s, got, want[i])
		}
	}
}

// A service of yours starts when you do, and one of the system with the machine.
func TestAServiceSaysWhenItStarts(t *testing.T) {
	row := metric.Row{"name": "a.service", "title": "a", "about": "", "state": "running", "running": true, "failed": false, "at_start": true, "can_enable": true}
	for _, c := range []struct {
		user bool
		says string
	}{{true, "Starts at login"}, {false, "Starts at boot"}} {
		e := service(c.user, row)
		if e.Switch == nil || e.Switch.Label != c.says || !e.Switch.On {
			t.Errorf("user %v: switch %+v, want %q on", c.user, e.Switch, c.says)
		}
	}
}

// What else happens as a service is started or stopped is asked about first, where it is more than anybody would think.
func TestAServiceAsksAboutWhatElseHappens(t *testing.T) {
	asked := func(running bool, extra metric.Row) []view.Button {
		row := metric.Row{"name": "a.service", "title": "a", "about": "", "state": "running", "running": running, "failed": false, "at_start": true, "can_enable": true}
		maps.Copy(row, extra)
		e := service(false, row)
		return append(append([]view.Button{}, e.Buttons...), e.Asides...)
	}
	usual := "Anything that depends on this service stops working until it is started again."
	plain := asked(true, nil)
	if len(plain) != 2 || plain[0].Label != "Restart" || plain[1].Label != "Stop" || plain[1].Asks.Title != "Stop the system service a?" || plain[1].Asks.Body != usual {
		t.Errorf("plain: %+v", plain)
	}
	ends := asked(true, metric.Row{"stopping": "All closes."})
	if ends[0].Asks == nil || ends[0].Asks.Title != "Restart the system service a?" || ends[0].Asks.Body != "All closes." {
		t.Errorf("restart: %+v", ends[0].Asks)
	}
	if off := asked(false, nil); len(off) != 1 || off[0].Label != "Start" || off[0].Asks != nil {
		t.Errorf("off: %+v", off)
	}
	if st := asked(false, metric.Row{"starting": "It turns off."}); st[0].Asks == nil || st[0].Asks.Title != "Start the system service a?" {
		t.Errorf("starting: %+v", st[0].Asks)
	}
}

// One that has done its work does what it has for the shutdown as it is stopped, so that is always asked about.
func TestAFinishedServiceAsksFirst(t *testing.T) {
	of := func(stopping string) view.Entry {
		row := metric.Row{"name": "ufw.service", "title": "ufw", "about": "", "state": "exited", "running": true, "failed": false, "at_start": true, "can_enable": true, "stopping": stopping}
		return service(false, row)
	}
	e := of("")
	if len(e.Buttons) != 1 || len(e.Asides) == 0 {
		t.Fatalf("buttons %d asides %d", len(e.Buttons), len(e.Asides))
	}
	again, stop := e.Buttons[0], e.Asides[0]
	if again.Label != "Run again" || stop.Label != "Stop" || e.Value != "Finished" {
		t.Errorf("got %q %q %q", again.Label, stop.Label, e.Value)
	}
	if again.Asks.Title != "Run the system service ufw again?" || stop.Asks.Title != "Stop the system service ufw?" {
		t.Errorf("titles %q %q", again.Asks.Title, stop.Asks.Title)
	}
	for _, b := range []view.Button{again, stop} {
		if b.Asks == nil || !strings.Contains(b.Asks.Body, "at shutdown happens now") {
			t.Errorf("%s is not asked about its shutdown", b.Label)
		}
	}
	if e.Switch == nil {
		t.Error("no switch")
	}
	for _, b := range []view.Button{of("All closes.").Buttons[0], of("All closes.").Asides[0]} {
		if b.Asks == nil || b.Asks.Body != "All closes." {
			t.Errorf("%s asks %+v", b.Label, b.Asks)
		}
	}
}

// Of what a service says in two halves, the one that tells it from others comes first.
func TestAServiceTellsFirstWhatIsItsOwn(t *testing.T) {
	for _, c := range []struct{ about, want string }{
		{"Virtual filesystem service - disk device monitor", "Disk device monitor · Virtual filesystem service"},
		{"Virtual filesystem service", "Virtual filesystem service"},
		{"Self-contained tool", "Self-contained tool"},
		{"Unfinished - ", "Unfinished - "},
	} {
		if got := tellingFirst(c.about).String(); got != c.want {
			t.Errorf("tellingFirst(%q) = %q, want %q", c.about, got, c.want)
		}
	}
}
