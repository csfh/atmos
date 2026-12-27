package metrics

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// The scripts that run as root do what they should, here to files of a test. The programs of the system that they
// call only write down that they were.
func TestWhatRunsAsRoot(t *testing.T) {
	for name, c := range map[string]struct {
		script, input string
		// before and after are what is in the file called "it's $1", which is the first argument.
		before, after string
		args          []string
		calls         string
	}{
		"a file is written":           {script: writeFile, input: "a = 1\n", after: "a = 1\n"},
		"and something done":          {script: writeAnd, input: "a\n", after: "a\n", args: []string{"systemctl", "reload", "a b"}, calls: "systemctl reload a b"},
		"or nothing":                  {script: writeAnd, input: "a\n", after: "a\n"},
		"a file goes":                 {script: removeAnd, before: "a\n", args: []string{"systemctl", "reload", "x"}, calls: "systemctl reload x"},
		"one that isn't there":        {script: removeAnd},
		"the menu's time":             {script: setMenuTime, before: "a\ntimeout: 5\n", after: "a\ntimeout: 10\n", args: []string{"10", "/none", "/none/"}},
		"one that had none":           {script: setMenuTime, before: "a\n", after: "timeout: 10\na\n", args: []string{"10", "/none", "/none/"}},
		"a limit elsewhere":           {script: limitInFile, before: `x="quiet ttm.pages_limit=1 b"`, after: `x="quiet ttm.pages_limit=22 b"`, args: []string{`\1ttm.pages_limit=22`}, calls: "omarchy-boot-rebuild "},
		"one that comes first":        {script: limitInFile, before: `x="ttm.pages_limit=1"`, after: `x="ttm.pages_limit=22"`, args: []string{`\1ttm.pages_limit=22`}, calls: "omarchy-boot-rebuild "},
		"none any more":               {script: limitInFile, before: `x="quiet ttm.pages_limit=1 b"`, after: `x="quiet b"`, args: []string{""}, calls: "omarchy-boot-rebuild "},
		"rules without a device":      {script: writeDevice, before: "had\n", input: "rule\n", after: "rule\n", calls: "udevadm control --reload"},
		"rules that a device refuses": {script: writeDevice, input: "rule\n", before: "had\n", after: "had\n", args: []string{"/none/file", "1"}, calls: "fails"},
	} {
		dir := t.TempDir()
		file, called := filepath.Join(dir, "new folder", "it's $1"), filepath.Join(dir, "called")
		for _, program := range []string{"systemctl", "udevadm", "omarchy-boot-rebuild", "limine-enroll-config"} {
			script := "#!/bin/sh\necho \"" + program + " $*\" >> '" + called + "'\n"
			if err := os.WriteFile(filepath.Join(dir, program), []byte(script), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		if c.before != "" {
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(c.before), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		cmd := exec.Command("sh", append([]string{"-c", c.script, "sh", file}, c.args...)...)
		cmd.Env = []string{"PATH=" + dir + ":/usr/bin"}
		cmd.Stdin = strings.NewReader(c.input)
		said, err := cmd.CombinedOutput()
		if fails := c.calls == "fails"; fails != (err != nil) {
			t.Errorf("%s: %v: %s", name, err, said)
			continue
		} else if fails {
			c.calls = ""
		}
		after, _ := os.ReadFile(file)
		calls, _ := os.ReadFile(called)
		if string(after) != c.after || strings.TrimSuffix(string(calls), "\n") != c.calls {
			t.Errorf("%s: the file is %q, and it called %q", name, after, calls)
		}
	}
}

// Lines that somebody wrote stay as and where they are, and a value is changed where it is.
func TestOneLineIsChanged(t *testing.T) {
	is := func(l string) bool { return strings.HasPrefix(l, "a=") }
	for _, c := range []struct{ was, line, want string }{
		{"", "a=1", "a=1\n"},
		{"", "", ""},
		{"a=1\n", "", ""},
		{"b\na=1\nc\na=2\n", "a=3", "b\na=3\nc\n"},
		{"b\n\nc", "a=3", "b\n\nc\na=3\n"},
		{"b\na=1\nc\n", "", "b\nc\n"},
	} {
		lines := linesOf(c.was)
		if got := fileOf(withLine(lines, is, c.line)); got != c.want {
			t.Errorf("%q with %q is %q", c.was, c.line, got)
		}
		if fileOf(lines) != fileOf(linesOf(c.was)) {
			t.Errorf("%q itself was changed", c.was)
		}
	}
}
