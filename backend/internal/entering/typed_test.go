package entering

import (
	"math"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics" // the scales of the sliders
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// scaleOf is the slider of a metric that atmosd has.
func scaleOf(t *testing.T, name string) view.Scale {
	t.Helper()
	m, ok := metric.Named(name)
	if !ok {
		t.Fatalf("there is no metric %s", name)
	}
	return view.ScaleOf(m)
}

// The values are read as people type them.
func TestValuesAreReadAsPeopleTypeThem(t *testing.T) {
	for _, c := range []struct {
		metric, text string
		want         float64
	}{
		{"idle.lock", "7", 420},
		{"idle.lock", " 7 min ", 420},
		{"idle.lock", "25m", 1500},
		{"idle.lock", "90 s", 90},
		{"idle.lock", "1 h", 3600},
		{"idle.suspend", "1 h 20", 4800},
		{"idle.suspend", "1h 20min", 4800},
		{"idle.suspend", "1,5 hours", 5400},
		{"idle.lock", "2 min 30", 150},
		{"idle.lock", "Never", 0},
		{"idle.lock", "0", 0},
		// Only half minutes can be set.
		{"idle.lock", "100 s", 90},
		{"audio.volume", "37", 37},
		{"audio.volume", "37 %", 37},
		{"windows.gaps_in", "12PX", 12},
		{"input.sensitivity", "-0,25", -0.25},
		{"accessibility.zoom", "1.5x", 1.5},
		{"accessibility.zoom", "2×", 2},
		{"windows.inactive_opacity", "85%", 0.85},
		{"windows.inactive_opacity", "100", 1},
		{"tweaks.file_watches", "524,288", 524_288},
		{"input.repeat_rate", "40/s", 40},
		{"displays.night_light_temperature", "4000 k", 4000},
	} {
		got, err := Typed(scaleOf(t, c.metric), c.text)
		if err != nil || got != c.want {
			t.Errorf("%s %q = %v, %v; want %v", c.metric, c.text, got, err, c.want)
		}
	}
	for _, c := range []struct {
		metric, text, why string
	}{
		{"idle.lock", "soon", "Type a time, such as 7 min or 1 h 20 min"},
		{"idle.lock", "5 px", "Type a time, such as 7 min or 1 h 20 min"},
		{"idle.lock", "", "Type a time, such as 7 min or 1 h 20 min"},
		{"idle.lock", "2 h", "The longest time is 1 h"},
		{"windows.gaps_in", "5 min", "Type a number, such as 20 px"},
		{"windows.gaps_in", "NaN", "Type a number, such as 20 px"},
		{"windows.gaps_in", "41", "The highest value is 40 px"},
		{"windows.gaps_in", "-3", "The lowest value is 0 px"},
	} {
		_, err := Typed(scaleOf(t, c.metric), c.text)
		if err == nil || err.Error() != c.why {
			t.Errorf("%s %q gave %v; want %q", c.metric, c.text, err, c.why)
		}
	}
}

// Whatever a slider says its value is can be typed back, to the same value.
func TestEveryValueIsReadAsItIsWritten(t *testing.T) {
	sliders := 0
	defer func() {
		if sliders < 10 {
			t.Errorf("only %d sliders were checked", sliders)
		}
	}()
	for _, m := range metric.All() {
		if m.Kind != metric.KindLevel || m.Write == nil {
			continue
		}
		sliders++
		s := view.ScaleOf(m)
		for _, place := range []float64{0, 0.2, 0.5, 0.9, 1} {
			v := at(s, place)
			said := s.Write.Write(v)
			read, err := Typed(s, said)
			if err != nil || math.Abs(read-v) > 1e-6 {
				t.Errorf("%s says %q for %v, and reads %v, %v", m.Name, said, v, read, err)
			}
		}
	}
}

// at is the value to choose that is nearest to a place along a slider, from 0 to 1.
func at(s view.Scale, place float64) float64 {
	if len(s.Stops) == 0 {
		return s.Snap(s.Min + place*(s.Max-s.Min))
	}
	return s.Stops[int(math.Round(place*float64(len(s.Stops)-1)))]
}

// A control of a device has a scale of its own, and writes its unit after its number.
func TestAControlOfADeviceHasAScaleOfItsOwn(t *testing.T) {
	turn := view.Scale{Min: -10, Max: 10, Step: 1, Write: words.Format{Decimals: 3, Short: true, Unit: "°"}}
	time := view.Scale{Min: 0.3, Max: 204.7, Step: 0.1, Write: words.Format{Decimals: 3, Short: true, Unit: " ms"}}
	for _, c := range []struct {
		scale view.Scale
		text  string
		want  float64
		err   string
	}{
		{turn, "-3°", -3, ""},
		{turn, "4.4", 4, ""},
		{turn, "11", 0, "The highest value is 10°"},
		{time, "25 ms", 25, ""},
		{time, "0,5", 0.5, ""},
		{time, "long", 0, "Type a number, such as 102.5 ms"},
	} {
		got, err := Typed(c.scale, c.text)
		if (err == nil) != (c.err == "") || err != nil && err.Error() != c.err || err == nil && got != c.want {
			t.Errorf("%q gave %v, %v; want %v, %q", c.text, got, err, c.want, c.err)
		}
	}
	if got := turn.Write.Write(math.Copysign(0, -1)); got != "0°" {
		t.Errorf("minus zero is written %q", got)
	}
	if got := time.Write.Write(0.1 + 0.2); got != "0.3 ms" {
		t.Errorf("0.1 + 0.2 is written %q", got)
	}
}
