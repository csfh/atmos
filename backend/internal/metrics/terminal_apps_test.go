package metrics

import (
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestTerminalCommand(t *testing.T) {
	h := metric.NewHost(machine(t, "before"), time.Now())
	for typed, want := range map[string]string{
		" omarchy-dock ":                "omarchy-dock",
		"omarchy-dock --all 'a | b' 5%": "omarchy-dock --all 'a | b' 5%%",
		"/usr/bin/omarchy-dock -x":      "/usr/bin/omarchy-dock -x",
		"":                              "a single line",
		"omarchy-dock\nreboot":          "a single line",
		"omarchy-dock | less":           "can't use | outside of quotes",
		"omarchy-dock $HOME":            "can't use $ outside of quotes",
		"omarchy-dock 'a":               "without another to close it",
		"'omarchy-dock'":                "has to start with the name of a program",
		"--help":                        "has to start with the name of a program",
		"nothing-like-it":               "nothing-like-it, which isn't an installed program",
		"../bin/omarchy-dock":           "isn't an installed program",
		"~/gone":                        h.Home("gone") + ", which isn't an installed program",
	} {
		got, _, err := terminalCommand(h, typed)
		if err != nil {
			if !strings.Contains(err.Error(), want) || !strings.HasPrefix(err.Error(), "the command ") {
				t.Errorf("%q: %v", typed, err)
			}
		} else if got != want {
			t.Errorf("%q: %q, not %q", typed, got, want)
		}
	}
}

func TestATerminalAppNeverReplacesAnApp(t *testing.T) {
	h := metric.NewHost(machine(t, "before"), time.Now())
	before := h.Did()
	for _, name := range []string{"Mail", "firefox", "removed", "a/b"} {
		if _, err := addTerminalApp(h, metric.Args{"name": name, "command": "omarchy-dock"}); err == nil {
			t.Errorf("%s is replaced", name)
		}
	}
	if did := h.Did(); !slices.Equal(did, before) {
		t.Errorf("it ran %q", did)
	}
}
