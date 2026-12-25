package metrics

import "testing"

func TestSummoned(t *testing.T) {
	for said, fails := range map[string]bool{"ok\n": false, "": false, "unknown\n": true} {
		if err := summoned(said, "clipboard"); (err != nil) != fails {
			t.Errorf("%q: %v", said, err)
		}
	}
}
