package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestWhereTheWeatherIsFor(t *testing.T) {
	root := machine(t, "before")
	file := filepath.Join(root, "home/user", weatherFile)
	for text, want := range map[string]string{
		`{"name": " Aarhus ", "latitude": 56.15, "longitude": 10.2, "country": "DK"}`: "Aarhus",
		`{"name": "Malibu"}`:                     "Malibu",
		`{"latitude": 56.15, "longitude": 10.2}`: "56.15,10.2",
		`{"name": 3}`:                            "",
		`{`:                                      "",
		"":                                       "",
	} {
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
		if got, err := weatherLocation(metric.NewHost(root, time.Now())); got != want || err != nil {
			t.Errorf("%s: %q, %v", text, got, err)
		}
	}
	bar := filepath.Join(root, "home/user", shellConfig)
	if err := os.WriteFile(bar, []byte(`{"bar": {"layout": {"left": ["omarchy.clock"]}}}`), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := weatherLocation(metric.NewHost(root, time.Now())); err == nil || err.Error() != "the weather isn't on the bar" {
		t.Errorf("without it on the bar: %v", err)
	}
}
