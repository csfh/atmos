package terminal

import (
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics"
)

func TestASettingSaysWhatItCanBe(t *testing.T) {
	named := func(name string) metric.Metric { m, _ := metric.Named(name); return m }
	for _, c := range []struct {
		m       metric.Metric
		offered []string
		want    string
	}{
		{named("idle.stay_awake"), nil, "on or off"},
		{metric.Metric{Name: "a", Kind: metric.KindLevel, Max: 3600, Unit: metric.Seconds}, nil, "0 to 3600 seconds"},
		{metric.Metric{Name: "a", Kind: metric.KindChoice, Options: []string{"top", "left"}}, nil, "top, left"},
		{metric.Metric{Name: "a", Kind: metric.KindChoice}, []string{"mic"}, "mic"},
		{metric.Metric{Name: "a", Kind: metric.KindChoice}, nil, "see `atmos list a`"},
		{metric.Metric{Name: "a", Kind: metric.KindText}, nil, "text"},
	} {
		if got := holds(c.m, c.offered); got != c.want {
			t.Errorf("%v: %q, not %q", c.m.Kind, got, c.want)
		}
	}
	action := metric.Action{Takes: []metric.Column{metric.TextColumn("path"), metric.FlagColumn("on").Optional()}}
	if got := takes(action); got != "path=TEXT [on=on|off]" {
		t.Error(got)
	}
}

func TestArgumentsAreWhatTheActionTakes(t *testing.T) {
	action := metric.Action{Name: "a.b", Takes: []metric.Column{
		metric.TextColumn("path"), metric.FlagColumn("on"), metric.NumberColumn("volume", metric.Percent),
	}}
	args, err := arguments(action, []string{"path=a=b", "on=off", "volume=40"})
	if err != nil || args["path"] != "a=b" || args["on"] != false || args["volume"] != 40.0 {
		t.Error(args, err)
	}
	for given, why := range map[string]string{
		"on=maybe": "on is on or off, not maybe", "volume=loud": "volume is a number, not loud",
		"path": "`path` is not NAME=VALUE", "file=x": "a.b takes no file, only path, on, volume",
	} {
		if _, err := arguments(action, []string{given}); err == nil || err.Error() != why {
			t.Errorf("%s: %v", given, err)
		}
	}
	if _, err := arguments(metric.Action{Name: "a.b"}, []string{"file=x"}); err == nil || err.Error() != "a.b takes nothing" {
		t.Error(err)
	}
}

func TestAChangeIsALine(t *testing.T) {
	for want, row := range map[string]metric.Row{
		"idle.lock: 10 min → 15 min, undone": {"id": "3", "name": "idle.lock", "was": "600", "now": "900", "undone": true},
		"idle.stay_awake: Off → On":          {"id": "4", "name": "idle.stay_awake", "was": "false", "now": "true"},
		"keys.add_shortcut Paint":            {"id": "4", "name": "keys.add_shortcut", "of": "Paint"},
		// It has words of its own for some.
		"displays.set_mode Dell (refresh rate): 60 Hz → 48 Hz": {
			"name": "displays.set_mode", "of": "DP-1", "of_called": "Dell", "what": "Refresh rate",
			"was": "1x1@60", "now": "1x1@48", "was_called": "60 Hz", "now_called": "48 Hz",
		},
	} {
		if got := (Atmosd{}).change(row); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

func TestAStepOfAResetSaysWhatItDoes(t *testing.T) {
	for want, row := range map[string]metric.Row{
		"set back appearance.theme: Gruvbox → Nord": {
			"name": "appearance.theme", "was": "nord", "now": "gruvbox", "was_called": "Nord", "now_called": "Gruvbox",
		},
		"undo keys.add_shortcut Paint": {"name": "keys.add_shortcut", "of": "Paint"},
		"not set back displays.set_scale Dell: 2 → 1 (it is not connected)": {
			"name": "displays.set_scale", "of": "Dell", "was": "1", "now": "2", "why_not": "it is not connected",
		},
		"remove /etc/a, which asks for your password": {"file": "/etc/a", "does": "remove", "password": true},
	} {
		if got := (Atmosd{}).step(row); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

func TestAHistoryHasALineForEachStepOrChange(t *testing.T) {
	m, _ := metric.Named("cpu.usage")
	after := func(lines []string) (out []string) {
		for _, line := range lines {
			_, rest, _ := strings.Cut(line, "\t")
			out = append(out, rest)
		}
		return out
	}
	steps := metric.History{Points: map[string][][4]float64{"": {{0, 25, 10, 40}, {1, 5, 5, 5}}}}
	if got := after((Atmosd{}).recorded(m, steps)); !slices.Equal(got, []string{"25%\t10% to 40%", "5%"}) {
		t.Errorf("%q", got)
	}
	changes := metric.History{Changes: map[string][]metric.Change{"b": {{Value: 40.0}}, "a": {{Value: 30.0}}}}
	got := (Atmosd{}).recorded(m, changes)
	if len(got) != 2 || !strings.HasPrefix(got[0], "a\t") || !strings.HasSuffix(got[1], "\t40%") {
		t.Errorf("%q", got)
	}
}

func TestReadingsHaveALineForEachValue(t *testing.T) {
	lines := func(r metric.Reading) string {
		all, err := Atmosd{Metrics: metric.All()}.reading(r)
		if err != nil {
			t.Fatal(err)
		}
		return strings.Join(all, "\n")
	}
	for _, c := range []struct {
		r    metric.Reading
		want string
	}{
		{metric.Reading{Name: "cpu.usage", State: metric.OK, Values: metric.Values{"": 25.0}}, "cpu.usage\t25%"},
		{metric.Reading{Name: "cpu.thread.usage", State: metric.OK, Values: metric.Values{"10": 1.0, "2": 2.0}}, "cpu.thread.usage\t2\t2%\ncpu.thread.usage\t10\t1%"},
		{metric.Reading{Name: "cpu.usage", State: metric.Unavailable, Reason: "it broke"}, "cpu.usage\tunavailable: it broke"},
		{metric.Reading{Name: "apps.installed", State: metric.OK}, "apps.installed\tnone"},
		{metric.Reading{Name: "apps.installed", State: metric.OK, Rows: []metric.Row{{"id": "x"}}}, "apps.installed\t{\"id\":\"x\"}"},
	} {
		if got := lines(c.r); got != c.want {
			t.Errorf("%q, not %q", got, c.want)
		}
	}
}
