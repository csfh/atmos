package metrics

import (
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestProgramName(t *testing.T) {
	root := t.TempDir()
	for pid, line := range map[string]string{
		"1": "/usr/lib/xdg-desktop-portal-hyprland\x00",
		"2": "/bin/bash\x00/usr/bin/omarchy-launch-screensaver\x00force\x00",
		"3": "/opt/some where/superwhisper-indicator --type=renderer --dir=/a/b",
		"4": "/usr/lib/firefox/firefox\x00-contentproc\x00",
		"5": "",
		"7": "/proc/self/exe\x00worker\x00",
		"8": "node\x00/usr/bin/some-server\x00",
	} {
		file := filepath.Join(root, "proc", pid, "cmdline")
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(line), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for pid, program := range map[string]string{"7": "/opt/talk/talk (deleted)", "8": "/usr/bin/node"} {
		if err := os.Symlink(program, filepath.Join(root, "proc", pid, "exe")); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for _, c := range [][3]string{
		{"7", "exe", "talk"},
		{"8", "node-MainThread", "node"},
		{"8", "MainThread", "node"},
		{"5", "MainThread", "MainThread"}, // somebody else's, whose file can't be seen
		{"1", "xdg-desktop-por", "xdg-desktop-portal-hyprland"},
		{"2", "omarchy-launch-", "omarchy-launch-screensaver"},
		{"3", "superwhisper-in", "superwhisper-indicator"},
		{"4", "Isolated Web Co", "Isolated Web Co"},
		{"5", "kworker/u64:3-e", "kworker/u64:3-e"},
		{"6", "xdg-desktop-por", "xdg-desktop-por"},
		{"1", "xdg-desktop", "xdg-desktop"},
	} {
		if got := programName(h, c[0], c[1]); got != c[2] {
			t.Errorf("%q is called %q, not %q", c[1], got, c[2])
		}
	}
}

// Several terminals of one name are told apart by where they are.
func TestLikeProgramsHaveTheirFolder(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	in := map[string]string{"1": h.Home("Work/a"), "2": h.Home(""), "3": "/srv/b (deleted)", "4": "/x", "5": "/y", "6": "/y", "7": "/z"}
	var all []*program
	for pid, name := range map[string]string{"1": "agent", "2": "agent", "3": "agent", "4": "single", "5": "same", "6": "same", "7": "agent", "8": "agent"} {
		dir := filepath.Join(root, "proc", pid)
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
		if folder := in[pid]; folder != "" {
			if err := os.Symlink(folder, dir+"/cwd"); err != nil {
				t.Fatal(err)
			}
		}
		all = append(all, &program{pid: pid, name: "x" + pid, app: name, own: pid != "7"})
	}
	tellApart(h, all)
	got := map[string]string{}
	for _, p := range all {
		if p.folder != "" {
			got[p.pid] = p.folder
		}
	}
	if want := map[string]string{"1": "~/Work/a", "2": "~", "3": "/srv/b"}; !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
}

// A Windows program has the icon of the app that was opened to start it, and no other program has.
func TestAWindowsProgramHasTheIconOfItsLauncher(t *testing.T) {
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	launcher := h.Home(".local/share/applications/game.desktop")
	put := func(file, text string) {
		t.Helper()
		if err := os.WriteFile(filepath.Join(root, file), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	put(launcher, "[Desktop Entry]\nType=Application\nName=The Game\nIcon=atmos-test-browser\nExec=play-it\n")
	put(h.Home("game.desktop"), "[Desktop Entry]\nIcon=atmos-test-browser\n")
	const line, opened = `C:\Game.exe`, "GIO_LAUNCHED_DESKTOP_FILE="
	for what, c := range map[string]struct {
		exe, environment string
		has              bool
	}{
		"one opened from its launcher":       {"/wine64-preloader", "SECRET=1\x00" + opened + launcher + "\x00HOME=/", true},
		"what Wine runs beside it":           {"/usr/bin/wineserver", opened + launcher, true},
		"one started in a terminal":          {"/wine64-preloader", "SECRET=1\x00HOME=/", false},
		"a file that isn't in the menu":      {"/wine64-preloader", opened + h.Home("game.desktop"), false},
		"a launcher that is gone":            {"/wine64-preloader", opened + h.Home(".local/share/applications/gone.desktop"), false},
		"what isn't a launcher":              {"/wine64-preloader", opened + "/etc/passwd", false},
		"another program from that launcher": {"/usr/bin/play-it-now", opened + launcher, false},
	} {
		aProcess{pid: "4242", name: "Game.exe", parent: "1", job: "4242", began: "5", exe: c.exe, line: line}.write(t, root)
		put("proc/4242/environ", c.environment)
		h := metric.NewHost(root, time.Now())
		rows, err := new(workload).programs(h)
		at := slices.IndexFunc(rows, func(r metric.Row) bool { return r["pid"] == "4242" })
		if err != nil || at < 0 {
			t.Fatalf("%s: %v, %v", what, rows, err)
		}
		if icon := rows[at]["icon"]; (icon != "") != c.has {
			t.Errorf("%s: %q", what, icon)
		}
	}
	if icon := launcherIcon(h, "../proc/4242"); icon != "" {
		t.Errorf("no process: %q", icon)
	}
}
