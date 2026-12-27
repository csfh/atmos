package metrics

import (
	"errors"
	"testing"
)

func TestFlatpakSize(t *testing.T) {
	for text, want := range map[string]float64{"474.7\u00a0MB": 474.7e6, "1.2 GB": 1.2e9, "12 kB": 12e3, "": 0, "?": 0, "3 things": 0} {
		if got := flatpakSize(text); got != want {
			t.Errorf("%q: %v, not %v", text, got, want)
		}
	}
}

// What checkupdates says is told in plain words, where that is known.
func TestWhyUpdatesAreNotKnown(t *testing.T) {
	const offline = "the package servers did not answer. Check the internet connection"
	for said, want := range map[string]string{
		"sh: ==> ERROR: Cannot fetch updates":            offline,
		"sh did not answer":                              offline,
		"sh: ==> ERROR: Cannot find the fakeroot binary": "sh: ==> ERROR: Cannot find the fakeroot binary",
	} {
		if got := notLooked(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q, not %q", said, got, want)
		}
	}
}
