package charts

import (
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics" // what charts are of
)

func all(string) bool { return true }

func named(lines []line) string {
	names := make([]string, len(lines))
	for i, l := range lines {
		names[i] = l.name
	}
	return strings.Join(names, ", ")
}

func points(peaks map[string]float64) map[string][]point {
	out := map[string][]point{}
	for name, v := range peaks {
		out[name] = []point{{0, v, v, v}}
	}
	return out
}

func TestAChartShowsTheHighestLinesAndAllOfAShare(t *testing.T) {
	lines, which := drawn("gpu.usage", points(map[string]float64{"a": 0, "b": 20, "c": 40, "d": 60, "e": 80, "f": 100}), all)
	if named(lines) != "c, d, e, f" || which != "The 4 highest of 6" {
		t.Errorf("it shows %s: %s", named(lines), which)
	}
	for unit, want := range map[metric.Unit]float64{metric.Percent: 100, metric.Celsius: 120} {
		if got := scale(unit, lines); got != want {
			t.Errorf("the scale of %v goes to %v", unit, got)
		}
	}
	if got := scale(metric.Celsius, nil); got != 60 {
		t.Errorf("without a line it goes to %v", got)
	}
}

func TestWhatIsMeasuredGoesBeforeWhatWas(t *testing.T) {
	many := map[string]float64{"a": 9, "b": 8, "c": 1, "d": 2, "e": 3}
	for _, c := range []struct {
		peaks             map[string]float64
		now, lines, which string
	}{
		{many, "abcde", "a, b, d, e", "The 4 highest of 5"},
		{many, "cde", "c, d, e", ""},
		// Nothing was read yet.
		{many, "", "a, b, d, e", "The 4 highest of 5"},
		// There is room for the one that is gone.
		{map[string]float64{"a": 9, "c": 1}, "c", "a, c", ""},
	} {
		lines, which := drawn("gpu.usage", points(c.peaks), func(name string) bool { return strings.Contains(c.now, name) })
		if named(lines) != c.lines || which != c.which {
			t.Errorf("with %q measured it shows %s: %q", c.now, named(lines), which)
		}
	}
}

func TestSensorsThatSayLittleMakeRoom(t *testing.T) {
	// Connectors without a fan, but not all the fans of a machine that is at rest.
	fans, which := drawn("sensors.fans", points(map[string]float64{"Mainboard 1": 900, "Mainboard 2": 0, "RX 6900": 1200}), all)
	if named(fans) != "Mainboard 1, RX 6900" || which != "" {
		t.Errorf("of the fans it shows %s: %q", named(fans), which)
	}
	if rest, _ := drawn("sensors.fans", points(map[string]float64{"1": 0, "2": 0}), all); len(rest) != 2 {
		t.Errorf("of fans at rest it shows %s", named(rest))
	}
	const card = "AMD Radeon RX 6900 XT"
	sensors := map[string]float64{
		"AMD Radeon Graphics": 40, card: 61, card + " hot spot": 95, card + " memory": 66,
		"Mainboard near processor": 88, "Mainboard processor estimate": 90, "Processor": 89,
	}
	hot, which := drawn("sensors.temperature", points(sensors), all)
	if named(hot) != "AMD Radeon Graphics, "+card+" hot spot, Mainboard processor estimate, Processor" || which != "The hottest sensor of each device" {
		t.Errorf("of the sensors it shows %s: %q", named(hot), which)
	}
	sensors["Wi-Fi"] = 50
	hot, which = drawn("sensors.temperature", points(sensors), all)
	if len(hot) != most || !slices.ContainsFunc(hot, func(l line) bool { return l.name == "Wi-Fi" }) || which != "The 4 hottest of 5 devices" {
		t.Errorf("with one more it shows %s: %q", named(hot), which)
	}
	// All of a few are shown.
	few := points(map[string]float64{card: 61, card + " hot spot": 95, card + " memory": 66, "Mainboard near processor": 88})
	if lines, _ := drawn("sensors.temperature", few, all); len(lines) != 4 {
		t.Errorf("of a few it shows %s", named(lines))
	}
}
