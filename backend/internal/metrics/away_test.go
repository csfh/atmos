package metrics

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"sync/atomic"
	"testing"
	"testing/synctest"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// room is a desktop that notes what is done to it, and when.
type room struct {
	began      time.Time
	kept, self atomic.Bool
	did        []string
}

func (r *room) note(what string) {
	r.did = append(r.did, fmt.Sprintf("%s %s", time.Since(r.began).Round(time.Second), what))
}
func (r *room) keptAwake() bool { return r.kept.Load() }
func (r *room) selfMade() bool  { return r.self.Load() }
func (r *room) darken()         { r.note("dim") }
func (r *room) brighten()       { r.note("bright") }
func (r *room) sleep()          { r.note("sleep") }

func TestAwayDimsAndSuspendsOnlyWhenNobodyIsThere(t *testing.T) {
	const minute = time.Minute
	for name, c := range map[string]struct {
		away
		after func(r *room, quiet chan<- bool)
		want  []string
	}{
		"both, and somebody comes back": {away{2 * minute, 10 * minute}, func(_ *room, quiet chan<- bool) {
			quiet <- true // which is told after five seconds
			time.Sleep(3 * minute)
			quiet <- false
			time.Sleep(20 * minute)
		}, []string{"1m55s dim", "3m0s bright"}},
		"it sleeps, and again when it wakes up alone": {away{2 * minute, 10 * minute}, func(_ *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(21 * minute)
			quiet <- false
		}, []string{"1m55s dim", "9m55s sleep", "19m55s sleep", "21m0s bright"}},
		"short breaks don't add up": {away{suspend: minute}, func(_ *room, quiet chan<- bool) {
			for range 5 {
				quiet <- true
				time.Sleep(50 * time.Second)
				quiet <- false
				time.Sleep(10 * time.Second)
			}
		}, nil},
		"a film counts as somebody": {away{minute, 3 * minute}, func(r *room, quiet chan<- bool) {
			r.kept.Store(true)
			quiet <- true
			time.Sleep(4*minute + 50*time.Second)
			r.kept.Store(false) // last asked at 4m30s
			time.Sleep(4*minute + 10*time.Second)
			quiet <- false
		}, []string{"5m30s dim", "7m30s sleep", "9m0s bright"}},
		"the screensaver is not somebody": {away{dim: minute, suspend: 5 * minute}, func(r *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(2 * minute)
			r.self.Store(true)
			quiet <- false
			time.Sleep(5 * time.Second)
			quiet <- true
			r.self.Store(false)
			time.Sleep(2 * minute)
			quiet <- false
		}, []string{"55s dim", "4m5s bright"}},
		"somebody comes just as it starts": {away{dim: minute}, func(r *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(2 * minute)
			r.self.Store(true)
			quiet <- false
			time.Sleep(minute)
		}, []string{"55s dim", "2m7s bright"}},
		"it ends while dimmed": {away{dim: minute}, func(_ *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(2 * minute)
		}, []string{"55s dim", "2m0s bright"}},
	} {
		t.Run(name, func(t *testing.T) {
			synctest.Test(t, func(t *testing.T) {
				ctx, stop := context.WithCancel(t.Context())
				r := &room{began: time.Now()}
				quiet := make(chan bool)
				ended := make(chan struct{})
				go func() { defer close(ended); c.run(ctx, quiet, r) }()
				c.after(r, quiet)
				synctest.Wait()
				stop()
				<-ended
				if !slices.Equal(r.did, c.want) {
					t.Errorf("did %q, not %q", r.did, c.want)
				}
			})
		})
	}
}

func TestScreensGoBackToWhatTheyWere(t *testing.T) {
	root := t.TempDir()
	put := func(path, text string) {
		t.Helper()
		full := filepath.Join(root, path)
		_ = os.MkdirAll(filepath.Dir(full), 0o755)
		if err := os.WriteFile(full, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	put("hyprland.json", `{"monitors all": [{"name": "DP-1"}, {"name": "DP-2"}, {"name": "HDMI-A-1"}]}`)
	const ask = "commands/omarchy-brightness-display --monitor "
	put(ask+"DP-1", "80\n")
	put(ask+"DP-2", "5\n") // darker than that already; the third doesn't say
	h := metric.NewHost(root, time.Now())
	d := &desk{h: h}
	d.darken()
	if text, _ := h.Fresh().Text(h.Home(dimmedFile)); text != `{"DP-1":{"Was":80,"To":10}}`+"\n" {
		t.Errorf("remembered %q", text)
	}

	// Cut off here, and started anew with the screen still dark.
	put(ask+"DP-1", "10\n")
	d = &desk{h: h.Fresh()}
	go func() {
		for range 200 { // the screen follows
			if slices.Contains(h.Did(), "omarchy-brightness-display --no-osd --monitor DP-1 80%") {
				_ = os.WriteFile(filepath.Join(root, ask+"DP-1"), []byte("80\n"), 0o644)
				return
			}
			time.Sleep(5 * time.Millisecond)
		}
	}()
	d.recover()
	want := []string{"omarchy-brightness-display --no-osd --monitor DP-1 10%", "omarchy-brightness-display --no-osd --monitor DP-1 80%"}
	if did := slices.Compact(h.Did()); !slices.Equal(did, want) {
		t.Errorf("did %q", did)
	}
	if h.Exists(h.Home(dimmedFile)) {
		t.Error("the note was left behind")
	}
}

func TestTheShellSaysWhoKeepsItAwake(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	d := &desk{h: h}
	says := func(file, text string) {
		t.Helper()
		_ = os.MkdirAll(filepath.Dir(file), 0o755)
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	just := time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
	for text, want := range map[string][2]bool{
		`{"enabled":true,"timers":{"screensaverLaunchGrace":false},"lastEvent":"starting","lastEventAt":""}`:                          {false, false},
		`{"enabled":false,"timers":{"screensaverLaunchGrace":false},"lastEvent":"starting","lastEventAt":""}`:                         {true, false},
		`{"enabled":true,"timers":{"screensaverLaunchGrace":true},"lastEvent":"idle-monitor: active","lastEventAt":"` + just + `"}`:   {false, true},
		`{"enabled":true,"timers":{},"lastEvent":"process-start: lock omarchy-system-lock","lastEventAt":"` + just + `"}`:             {false, true},
		`{"enabled":true,"timers":{},"lastEvent":"process-start: lock omarchy-system-lock","lastEventAt":"2026-01-01T10:00:00.000Z"}`: {false, false},
	} {
		says(filepath.Join(root, "commands/omarchy-shell idle status"), text)
		if got := [2]bool{d.keptAwake(), d.selfMade()}; got != want {
			t.Errorf("%s: %v", text, got)
		}
	}
	// Without the shell, its switch still counts.
	says(filepath.Join(root, "commands/omarchy-shell idle status"), "")
	if d.keptAwake() {
		t.Error("kept awake by nothing")
	}
	says(h.Path(h.Home(omarchyState+"indicators/stay-awake")), "")
	if !d.keptAwake() {
		t.Error("the switch doesn't count")
	}
}
