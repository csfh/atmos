package metrics

import (
	"errors"
	"os"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// All that a program plays is set to the same, and each goes back to how it was. What was done since stays.
func TestEachThingThatAProgramPlaysGoesBack(t *testing.T) {
	root := t.TempDir()
	if err := os.Mkdir(root+"/commands", 0o755); err != nil {
		t.Fatal(err)
	}
	// Another film began after the change, and what is number 2 was muted since.
	playing := `[{"index":1,"mute":false,"volume":{"mono":{"value_percent":"30%"}},"properties":{"application.name":"Films"}},
		{"index":2,"mute":true,"volume":{"mono":{"value_percent":"30%"}},"properties":{"application.name":"Films"}},
		{"index":3,"mute":false,"volume":{"mono":{"value_percent":"90%"}},"properties":{"application.name":"Films"}},
		{"index":4,"mute":false,"volume":{"mono":{"value_percent":"30%"}},"properties":{"application.name":"Songs"}}]`
	if err := os.WriteFile(root+"/commands/pactl -f json list sink-inputs", []byte(playing), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	of := metric.Args{"program": "Films", "each": `{"1":{"volume":80,"muted":true},"2":{"volume":40,"muted":false}}`}
	_, louder := h.Act("audio.set_program_volume", of.With("volume", 80.0))
	_, silent := h.Act("audio.mute_program", of.With("on", true))
	want := []string{
		"pactl set-sink-input-volume 1 80%", "pactl set-sink-input-mute 1 1", "pactl set-sink-input-volume 2 40%", "pactl set-sink-input-volume 3 80%",
		"pactl set-sink-input-mute 1 1", "pactl set-sink-input-mute 2 0", "pactl set-sink-input-mute 3 1",
	}
	if err := errors.Join(louder, silent); err != nil || !slices.Equal(h.Did(), want) {
		t.Errorf("%v %q", err, h.Did())
	}
}
