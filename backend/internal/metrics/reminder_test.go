package metrics

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// The reminder counts the updates, and looks again while the servers can't be reached.
func TestReminderOfUpdates(t *testing.T) {
	_, line, _ := strings.Cut(reminderService, "ExecStart=/bin/sh -c '")
	line, _, _ = strings.Cut(line, "'\n")
	const one, two = "a 1-1 -> 2-1", "a 1-1 -> 2-1\nb 3-1 -> 4-1"
	for _, c := range []struct {
		name, look, want string
		waits            int
	}{
		{"one", "echo '" + one + "'", "1 package can be updated.", 0},
		{"two", "echo '" + two + "'", "2 packages can be updated.", 0},
		{"none", "exit 2", "", 0},
		{"late", "[ $(wc -c <waited) -ge 3 ] || exit 1; echo '" + two + "'", "2 packages can be updated.", 3},
		{"never", "exit 1", "", 12},
	} {
		dir := t.TempDir()
		for name, does := range map[string]string{
			"checkupdates": c.look, "notify-send": `echo "$3" >said`, "sleep": "printf . >>waited",
		} {
			if err := os.WriteFile(filepath.Join(dir, name), []byte("#!/bin/sh\n"+does+"\n"), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		if err := os.WriteFile(filepath.Join(dir, "waited"), nil, 0o644); err != nil {
			t.Fatal(err)
		}
		// As systemd reads it.
		run := exec.Command("/bin/sh", "-c", strings.NewReplacer("\\\n", " ", "$$", "$", "%h", dir).Replace(line))
		run.Dir, run.Env = dir, []string{"PATH=" + dir + ":/usr/bin"}
		if out, err := run.CombinedOutput(); err != nil {
			t.Errorf("%s: %v: %s", c.name, err, out)
		}
		said, _ := os.ReadFile(filepath.Join(dir, "said"))
		waited, _ := os.ReadFile(filepath.Join(dir, "waited"))
		if !strings.HasPrefix(string(said), c.want) || (c.want == "") != (len(said) == 0) || len(waited) != c.waits {
			t.Errorf("%s: it said %q after %d waits", c.name, said, len(waited))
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
