package metrics

import (
	"fmt"
	"os"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// films has a program play these, each by its number, how loud it is and whether it is muted, besides another program.
func films(t *testing.T, root string, each ...string) {
	t.Helper()
	all := []string{`{"index":9,"mute":false,"volume":{"mono":{"value_percent":"30%"}},"properties":{"application.name":"Songs"}}`}
	for _, one := range each {
		var index, volume int
		var muted bool
		if _, err := fmt.Sscan(one, &index, &volume, &muted); err != nil {
			t.Fatal(err)
		}
		all = append(all, fmt.Sprintf(`{"index":%d,"mute":%v,"volume":{"mono":{"value_percent":"%d%%"}},"properties":{"application.name":"Films"}}`, index, muted, volume))
	}
	if err := os.MkdirAll(root+"/commands", 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(root+"/commands/pactl -f json list sink-inputs", []byte("["+strings.Join(all, ",")+"]"), 0o644); err != nil {
		t.Fatal(err)
	}
}

// All that a program plays is set to the same, and each goes back to how it was. What was done since stays.
func TestEachThingThatAProgramPlaysGoesBack(t *testing.T) {
	for name, c := range map[string]struct {
		action      string
		with        args
		before      []string
		does        []string
		after, back []string
	}{
		// Another film began after the change, and what is number 2 was muted since.
		"volume": {
			"audio.set_program_volume", args{"volume": 50.0},
			[]string{"1 130 false", "2 40 false"}, []string{"volume 1 50%", "volume 2 50%"},
			[]string{"1 50 false", "2 50 true", "3 90 false"}, []string{"volume 1 130%", "volume 2 40%", "volume 3 100%"},
		},
		"as loud as the loudest": {
			"audio.set_program_volume", args{"volume": 90.0},
			[]string{"1 90 false", "2 40 false"}, []string{"volume 2 90%"},
			[]string{"1 90 false", "2 90 false"}, []string{"volume 2 40%"},
		},
		// Number 1 was turned down since.
		"mute": {
			"audio.mute_program", args{"on": true},
			[]string{"1 80 false", "2 40 true"}, []string{"mute 1 1"},
			[]string{"1 20 true", "2 40 true", "3 90 true"}, []string{"mute 1 0", "mute 3 0"},
		},
		"unmute what is muted in part": {
			"audio.mute_program", args{"on": false},
			[]string{"1 80 false", "2 40 true"}, []string{"mute 2 0"},
			[]string{"1 80 false", "2 40 false"}, []string{"mute 2 1"},
		},
	} {
		t.Run(name, func(t *testing.T) {
			root := t.TempDir()
			films(t, root, c.before...)
			e := metric.NewEngine(metric.All(), root, nil)
			c.with["program"] = "Films"
			done, err := e.Do(c.action, c.with)
			if err != nil || done.Change == nil {
				t.Fatalf("%v %v", done.Change, err)
			}
			films(t, root, c.after...)
			if _, err := e.Undo(done.Change["id"].(string)); err != nil {
				t.Fatal(err)
			}
			var want []string
			for _, does := range slices.Concat(c.does, c.back) {
				want = append(want, "pactl set-sink-input-"+does)
			}
			if did := metric.NewHost(root, time.Now()).Did(); !slices.Equal(did, want) {
				t.Errorf("%q\nwant %q", did, want)
			}
		})
	}
}

// What an undo goes by is for atmosd to say, or a client could make a program louder than it may.
func TestNobodyElseSaysHowAProgramSounded(t *testing.T) {
	root := t.TempDir()
	films(t, root, "1 30 false")
	e := metric.NewEngine(metric.All(), root, nil)
	for _, with := range []args{{"volume": 40.0, "each": `{"1":{"volume":900}}`}, {"volume": 40.0, "former": `{"1":{"volume":900}}`}, {"volume": 900.0}} {
		with["program"] = "Films"
		if done, err := e.Do("audio.set_program_volume", with); err == nil {
			t.Errorf("%v: %v", with, done)
		}
	}
	if _, err := os.Stat(root + "/did"); err == nil {
		t.Error("something was changed")
	}
}
