package metrics

import (
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The messages are those of Hyprland 0.57 for files with these mistakes in them.
func TestMistakesInTheConfigurationAreToldByPlace(t *testing.T) {
	h := metric.NewHost(machine(t, "before"), time.Now())
	type rows = []metric.Row
	row := func(name, reason, file string) metric.Row {
		r := metric.Row{"name": "Hyprland " + name, "reason": reason}
		if file != "" {
			r["file"] = file
		}
		return r
	}
	const own = "/home/user/.config/hypr/"
	for what, c := range map[string]struct {
		lines string
		want  rows
	}{
		"nothing": {"", nil},
		"one": {
			own + "input.lua:12: unknown config key 'general.nosuch'",
			rows{row("input.lua:12", "unknown config key 'general.nosuch'", own+"input.lua")},
		},
		"two in one place": {
			own + "input.lua:2: unknown config key 'a'\n" + own + "input.lua:2: error setting 'b': not a number\n" + own + "input.lua:3: unknown config key 'c'",
			rows{
				row("input.lua:2", "unknown config key 'a'; error setting 'b': not a number", own+"input.lua"),
				row("input.lua:3", "unknown config key 'c'", own+"input.lua"),
			},
		},
		// Its path is cut off, and the functions that led there are of no use.
		"a call that fails": {
			"...user/.config/hypr/hyprland.lua:3: attempt to call a nil value (global 'nofunction')\nstack traceback:\n\t...user/.config/hypr/hyprland.lua:3: in local 'f'\n\t[C]: in function 'require'\n\t...user/.config/hypr/hyprland.lua:4: in main chunk\n" + own + "z.lua:1: unknown config key 'c'",
			rows{
				row("hyprland.lua:3", "attempt to call a nil value (global 'nofunction')", own+"hyprland.lua"),
				row("z.lua:1", "unknown config key 'c'", own+"z.lua"),
			},
		},
		"a file that can't be read": {
			"require(\"looks\"): error loading module 'looks' from file '" + own + "sub/looks.lua':\n\t....config/hypr/sub/looks.lua:2: unexpected symbol near '}'",
			rows{row("sub/looks.lua:2", "unexpected symbol near '}'", own+"sub/looks.lua")},
		},
		"a file that is gone": {
			own + "hyprland.lua:30: module 'hypr.foo' not found:\n\tno field package.preload['hypr.foo']\n\tno file '/usr/share/lua/5.5/hypr/foo.lua'",
			rows{row("hyprland.lua:30", "module 'hypr.foo' not found", own+"hyprland.lua")},
		},
		// Not the user's to change.
		"a file of Omarchy": {
			"/usr/share/omarchy/default/hypr/a.lua:1: unknown config key 'c'",
			rows{row("/usr/share/omarchy/default/hypr/a.lua:1", "unknown config key 'c'", "")},
		},
		"a .conf": {
			"Config error in file " + own + "hyprland.conf at line 7: invalid value\nConfig error in file " + own + "hyprland.conf: Unclosed category at EOF",
			rows{
				row("hyprland.conf:7", "invalid value", own+"hyprland.conf"),
				row("hyprland.conf", "Unclosed category at EOF", own+"hyprland.conf"),
			},
		},
		"no place": {"something else\nand more", rows{row("1", "something else", ""), row("2", "and more", "")}},
	} {
		// Hyprland may take the space before a line away.
		for _, lines := range []string{c.lines, strings.ReplaceAll(c.lines, "\t", "")} {
			got := configProblems(h, strings.Split(lines, "\n"))
			for _, row := range got {
				delete(row, "title")
			}
			if !reflect.DeepEqual(got, c.want) {
				t.Errorf("%s:\n got %v\nwant %v", what, got, c.want)
			}
		}
	}
}

func TestMistakesAreCalledByTheirPlace(t *testing.T) {
	for p, want := range map[problem]string{
		{name: "input.lua:12", file: "/a/input.lua", line: "12"}: "Hyprland: input.lua, line 12",
		{name: "looks.conf", file: "/a/looks.conf"}:              "Hyprland: looks.conf",
		{name: "a:b.conf", file: "/a/a:b.conf"}:                  "Hyprland: a:b.conf",
		{name: "1"}:                                              "Hyprland's configuration",
		{name: "2"}:                                              "Hyprland's configuration (2)",
	} {
		if got := p.title(); got != want {
			t.Errorf("%v: %q, not %q", p, got, want)
		}
	}
}

// Whoever can ask atmosd must not open any file with it.
func TestOnlyAFileWithAMistakeIsOpened(t *testing.T) {
	const own = "/home/user/.config/hypr/input.lua"
	root := machine(t, "before")
	said := `{"configerrors": ["` + own + `:2: unknown config key 'a'", "/usr/share/omarchy/default/hypr/a.lua:1: unknown config key 'a'"]}`
	if err := os.WriteFile(filepath.Join(root, "hyprland.json"), []byte(said), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	for _, file := range []string{"/etc/passwd", "/home/user/.config/hypr/hyprland.lua", "/usr/share/omarchy/default/hypr/a.lua", ""} {
		if _, err := h.Act("diagnostics.edit", metric.Args{"file": file}); err == nil {
			t.Errorf("%q was opened", file)
		}
	}
	if _, err := h.Act("diagnostics.edit", metric.Args{"file": own}); err != nil {
		t.Fatal(err)
	}
	if did := strings.Join(h.Did(), "\n"); !strings.Contains(did, "omarchy-launch-editor "+own) || strings.Count(did, "omarchy-launch-editor") != 1 {
		t.Errorf("did %s", did)
	}
}
