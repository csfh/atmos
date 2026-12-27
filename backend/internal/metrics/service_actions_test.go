package metrics

import (
	"errors"
	"testing"
)

func TestAServiceSaysWhyItFailed(t *testing.T) {
	for _, c := range []struct{ verb, said, want string }{
		{"restart", "Job for a.service failed because the control process exited with error code.", "a did not start: its program ended with an error"},
		{"start", "Job for a.service failed because a fatal signal was delivered to the control process.", "a did not start: its program crashed"},
		{"start", "Job for a.service failed because start of the service was attempted too often.", "a did not start: it has failed too often in a short time"},
		{"start", "Job for a.service failed because a timeout was exceeded.", "a did not start: it took too long"},
		{"stop", "Job for a.service timed out.", "a did not stop: it took too long"},
		{"stop", "Job for a.service canceled.", "a did not stop: systemd gives no reason"},
		{"start", "Job for a.service failed because of unavailable resources or another system error.", "a did not start: something that it needs is missing"},
		{"enable", "Access denied", "Access denied"},
		{"enable", "Failed to enable unit: File '/etc/systemd/system/display-manager.service' already exists and is a symlink to /usr/lib/systemd/system/greetd.service", "only one login screen can start at boot, which is greetd now"},
	} {
		if got := unserved(c.verb, "a.service", errors.New(c.said)); got.Error() != c.want {
			t.Errorf("%q is told as %q, not %q", c.said, got, c.want)
		}
	}
}

func TestWithoutThePasswordItIsNotAllowed(t *testing.T) {
	for said, want := range map[string]string{
		"Failed to restart cups.service: Access denied":                 "permission was not given",
		"Could not set time zone: Interactive authentication required.": "permission was not given",
		"Failed to restart cups.service: Unit cups.service not found.":  "Failed to restart cups.service: Unit cups.service not found.",
	} {
		if got := allowed(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q", said, got)
		}
	}
	if allowed(nil) != nil {
		t.Error("it was allowed")
	}
}
