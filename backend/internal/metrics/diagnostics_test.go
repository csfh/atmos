package metrics

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestDriveProblem(t *testing.T) {
	for _, c := range []struct {
		warnings          []any
		health, why, says string
	}{
		{nil, "Good", "", ""},
		{[]any{"temperature"}, "Too hot", "", "Fast One is too hot"},
		{[]any{"spare"}, "Failing", "its spare space is used up", "Fast One is failing: its spare space is used up"},
		{
			[]any{"temperature", "degraded", "readonly"}, "Failing", "it has had many errors, nothing can be written to it",
			"Fast One is failing: it has had many errors, nothing can be written to it",
		},
		{[]any{"pmr_readonly"}, "Failing", "pmr readonly", "Fast One is failing: pmr readonly"},
	} {
		health, why := nvmeHealth(c.warnings)
		says := driveProblem(metric.Row{"model": "Fast One", "health": health, "why": why})
		if health != c.health || why != c.why || says != c.says {
			t.Errorf("%v: %q, %q, %q", c.warnings, health, why, says)
		}
	}
	for health, want := range map[string]string{"Failing": "This drive is failing", "It doesn't say": ""} {
		if says := driveProblem(metric.Row{"model": "", "health": health}); says != want {
			t.Errorf("%q: %q", health, says)
		}
	}
}
