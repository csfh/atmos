package metrics

import "testing"

func TestFlatpakSize(t *testing.T) {
	for text, want := range map[string]float64{"474.7\u00a0MB": 474.7e6, "1.2 GB": 1.2e9, "12 kB": 12e3, "": 0, "?": 0, "3 things": 0} {
		if got := flatpakSize(text); got != want {
			t.Errorf("%q: %v, not %v", text, got, want)
		}
	}
}
