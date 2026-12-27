package metrics

import (
	"errors"
	"testing"
)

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

func TestUpdatable(t *testing.T) {
	for n, want := range []string{"Everything is up to date.", "1 package can be updated.", "2 packages can be updated."} {
		if got := updatable(n); got != want {
			t.Errorf("%d: %q", n, got)
		}
	}
}
