package metrics

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The window reads the same file for its own test: it hides what is typed by the name.
func TestAValueThatMayBeASecretIsKnown(t *testing.T) {
	var of struct {
		Names          []string
		Values, Others [][2]string
	}
	text, err := os.ReadFile("testdata/secrets.json")
	if err == nil {
		err = json.Unmarshal(text, &of)
	}
	if err != nil || len(of.Names) == 0 || len(of.Values) == 0 || len(of.Others) == 0 {
		t.Fatalf("no examples: %v", err)
	}
	for _, name := range of.Names {
		of.Values = append(of.Values, [2]string{name, "x"})
		// Nothing isn't hidden.
		of.Others = append(of.Others, [2]string{name, ""})
	}
	for _, l := range of.Values {
		if !isSecret(l[0], l[1]) {
			t.Errorf("%s=%s would be shown", l[0], l[1])
		}
	}
	for _, l := range of.Others {
		if isSecret(l[0], l[1]) {
			t.Errorf("%s=%s would be hidden", l[0], l[1])
		}
	}
}

// A file is only named when what it says is what the variable is, and the last one that is read at login wins.
func TestTheFileThatSetsAVariableIsNamed(t *testing.T) {
	for what, c := range map[string]struct {
		files map[string]string
		want  string
	}{
		"a line with export":        {map[string]string{"uwsm/default": "export WORD=two\n"}, "~/.config/uwsm/default"},
		"quotes and a remark":       {map[string]string{"uwsm/env": "  WORD=\"two\"  # why\n"}, "~/.config/uwsm/env"},
		"systemd's own folder":      {map[string]string{"environment.d/a.conf": "WORD='two'\n"}, "~/.config/environment.d/a.conf"},
		"Hyprland's file":           {map[string]string{"hypr/monitors.lua": "\thl.env(\"WORD\", \"two\", true) -- why\n"}, "~/.config/hypr/monitors.lua"},
		"the last that is read":     {map[string]string{"uwsm/env.d/50.conf": "WORD=two\n", "hypr/hyprland.lua": "hl.env('WORD', 'two')\n"}, "~/.config/hypr/hyprland.lua"},
		"another value":             {map[string]string{"uwsm/default": "WORD=three\n"}, ""},
		"another value after it":    {map[string]string{"uwsm/default": "WORD=two\n", "uwsm/env.d/50": "WORD=three\n"}, "~/.config/uwsm/default"},
		"a remark":                  {map[string]string{"uwsm/default": "# WORD=two\n", "hypr/a.lua": "-- hl.env(\"WORD\", \"two\")\n"}, ""},
		"what has to be worked out": {map[string]string{"uwsm/default": "WORD=$OTHER\n", "hypr/a.lua": "hl.env(\"WORD\", two)\n"}, ""},
		"a backup":                  {map[string]string{"hypr/hyprland.lua.bak": "hl.env(\"WORD\", \"two\")\n"}, ""},
		"another variable":          {map[string]string{"uwsm/default": "A_WORD=two\n"}, ""},
	} {
		root := t.TempDir()
		for name, text := range c.files {
			file := filepath.Join(root, "home/user/.config", name)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		h := metric.NewHost(root, time.Now())
		if got := setIn(h)("WORD", "two"); got != c.want {
			t.Errorf("%s: %q, not %q", what, got, c.want)
		}
	}
}
