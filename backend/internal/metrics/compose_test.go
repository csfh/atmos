package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Sequences are added, changed, and removed without touching what else is in the file, and never such that one
// takes the place of others.
func TestComposeSequences(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	file := filepath.Join(root, h.Home(composeFile))
	do := func(action string, args metric.Args, why string) {
		t.Helper()
		_, err := h.Fresh().Act(action, args)
		if (err == nil) != (why == "") || err != nil && !strings.Contains(err.Error(), why) {
			t.Errorf("%s %v: %v", action, args, err)
		}
	}
	is := func(want string) {
		t.Helper()
		text, _ := os.ReadFile(file)
		if string(text) != want {
			t.Errorf("%s\n\nwant\n%s", text, want)
		}
	}
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	x := filepath.Join(root, "/usr/share/X11/locale/en_US.UTF-8/Compose")
	if err := os.MkdirAll(filepath.Dir(x), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(x, []byte("<Multi_key> <s> <s>\t: \"ß\"\tssharp # SHARP S\n<Multi_key> <p> <o> <o> : \"💩\"\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	do("input.add_compose", metric.Args{"keys": "ss", "text": "x"}, "the keys s s already type ß")
	do("input.add_compose", metric.Args{"keys": "po", "text": "x"}, "the keys overlap with p o o, which type 💩")
	// Without a file the accents of X would be gone.
	do("input.add_compose", metric.Args{"keys": "omw", "text": ` On my "way" \o/ `}, "")
	is("include \"%L\"\n\n<Multi_key> <o> <m> <w> : \"On my \\\"way\\\" \\\\o/\"\n")
	rows, _ := composed(h.Fresh())
	if len(rows) != 1 || rows[0]["keys"] != "o m w" || rows[0]["text"] != `On my "way" \o/` || rows[0]["own"] != true {
		t.Error(rows)
	}

	before := "# mine\n<Multi_key> <U00E6> <Greek_a> : \"x\"\n<Multi_key> <space> <n> : \"Ann\" # name\n<dead_acute> <a> : \"á\""
	if err := os.WriteFile(file, []byte(before), 0o600); err != nil {
		t.Fatal(err)
	}
	// It reads none of X's, so there is nothing to lose.
	do("input.add_compose", metric.Args{"keys": "ss", "text": "x"}, "")
	do("input.remove_compose", metric.Args{"keys": "ss"}, "")
	before += "\n"
	do("input.add_compose", metric.Args{"keys": "n", "text": "x"}, "at least two")
	do("input.add_compose", metric.Args{"keys": "abcdefghij", "text": "x"}, "more than nine")
	do("input.add_compose", metric.Args{"keys": "a ж", "text": "x"}, "can't include")
	do("input.add_compose", metric.Args{"keys": "ab", "text": " "}, "the text can't be empty")
	do("input.add_compose", metric.Args{"keys": "ab", "text": "a\nb"}, "one line")
	do("input.add_compose", metric.Args{"keys": "SPACE n", "text": "x"}, "the keys Space n already type Ann")
	do("input.add_compose", metric.Args{"keys": "space n x", "text": "x"}, "the keys overlap with Space n")
	do("input.change_compose", metric.Args{"was": "x y", "keys": "a b", "text": "x"}, "no sequence of yours")
	do("input.remove_compose", metric.Args{"keys": "x y"}, "no sequence of yours")
	is(before)
	// What it was itself is no hindrance.
	do("input.change_compose", metric.Args{"was": "Space n", "keys": "space n +", "text": "Anna"}, "")
	is(strings.Replace(before, "<n> : \"Ann\"", "<n> <plus> : \"Anna\"", 1))
	do("input.remove_compose", metric.Args{"keys": "space n+"}, "")
	is(strings.Replace(before, "<Multi_key> <space> <n> : \"Ann\" # name\n", "", 1))
	if err := os.WriteFile(file, []byte(composeStart), 0o600); err != nil {
		t.Fatal(err)
	}
	do("input.add_compose", metric.Args{"keys": "ss", "text": "x"}, "already type ß")
	// One that somebody wrote in place of X's comes back all the same.
	if err := os.WriteFile(file, []byte(composeStart+"<Multi_key> <s> <s> : \"x\"\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	e := metric.NewEngine(metric.All(), root, nil)
	if _, err := e.Do("input.remove_compose", metric.Args{"keys": "ss"}); err != nil {
		t.Fatal(err)
	}
	is(composeStart)
	if _, err := e.Undo(""); err != nil {
		t.Fatal(err)
	}
	is(composeStart + "<Multi_key> <s> <s> : \"x\"\n")
	// It is one's own now, and changing it takes nothing more.
	do("input.change_compose", metric.Args{"was": "s s", "keys": "ss", "text": "y"}, "")
	is(composeStart + "<Multi_key> <s> <s> : \"y\"\n")
	if err := os.WriteFile(file, []byte("<Multi_key> <U00E6> <Greek_a> : \"x\"\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	// Its keys can't be typed, so it is only shown.
	if rows, _ := composed(h.Fresh()); len(rows) != 1 || rows[0]["own"] != false {
		t.Error(rows)
	}
}
