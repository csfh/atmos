package metrics

import (
	"errors"
	"fmt"
	"maps"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// aProcess is one of a made-up machine, with 100 pages in memory of which it shares 60.
type aProcess struct {
	pid, name, parent, job, exe, line, began string
	busy                                     int
}

func (p aProcess) write(t *testing.T, root string) {
	t.Helper()
	dir := filepath.Join(root, "proc", p.pid)
	if err := os.RemoveAll(dir); err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	for name, text := range map[string]string{
		"stat":    fmt.Sprintf("%s (%s) S %s %s 1 0 -1 0 0 0 0 0 %d 1 0 0 20 0 1 0 %s 0 100 0", p.pid, p.name, p.parent, p.job, p.busy, p.began),
		"statm":   "900 100 60 0 0 0 0",
		"cmdline": p.line + "\x00\x00",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if p.exe != "" {
		if err := os.Symlink(p.exe, filepath.Join(dir, "exe")); err != nil {
			t.Fatal(err)
		}
	}
}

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

func TestAtmosdDoesNotEndItself(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	for _, action := range []string{"system.end_process", "system.kill_process"} {
		_, err := h.Act(action, map[string]any{"pid": strconv.Itoa(os.Getpid())})
		if err == nil || !strings.Contains(err.Error(), "Atmos needs this program") {
			t.Errorf("%s: %v", action, err)
		}
	}
	if did := strings.Join(h.Did(), ""); did != "" {
		t.Errorf("it ran %q", did)
	}
}

// What kill says is told in plain words.
func TestWhyAProgramWasNotEnded(t *testing.T) {
	for said, want := range map[string]string{
		"kill: sending signal to 77 failed: No such process":         "this program has already ended",
		"kill: sending signal to 77 failed: Operation not permitted": "this program belongs to another user",
		"kill: is not installed":                                     "kill: is not installed",
	} {
		if got := notEnded(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q, not %q", said, got, want)
		}
	}
	if notEnded(nil) != nil {
		t.Error("a program that was ended has a problem")
	}
}

// A browser is one program, a shell and what it runs are two.
func TestPrograms(t *testing.T) {
	root, began := t.TempDir(), time.Now()
	all := []aProcess{
		{pid: "10", name: "browser", parent: "1", job: "10", exe: "/browser", busy: 3},
		{pid: "11", name: "browser", parent: "10", job: "10", exe: "/browser", busy: 6},
		{pid: "12", name: "Web (a) Content", parent: "11", job: "10", exe: "/browser", busy: 120}, // by what it runs
		{pid: "13", name: "cat", parent: "10", job: "10", exe: "/cat"},
		{pid: "20", name: "bash", parent: "1", job: "20", exe: "/bash", busy: 15},
		{pid: "21", name: "bash", parent: "20", job: "21", exe: "/bash", busy: 18}, // a script, which is a job of its own
		{pid: "30", name: "kworker/1", parent: "2", job: "0"},
		{pid: "31", name: "kworker/1", parent: "30", job: "0"},
		{pid: "40", name: "server", parent: "1", job: "40"}, // somebody else's
		{pid: "41", name: "helper", parent: "40", job: "40"},
		{pid: "50", name: "new", parent: "1", job: "50", busy: 29}, // The number was another's, that did more.
	}
	for _, p := range all {
		p.began, p.busy = "5", 7000
		p.write(t, root)
	}
	var w workload
	h := metric.NewHost(root, began)
	rows, err := w.programs(h)
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range rows {
		if row["cpu"] != 0.0 {
			t.Errorf("%v uses %v before anything is known of it", row["name"], row["cpu"])
		}
	}
	page := float64(os.Getpagesize())
	alone := func(cpu float64) [3]any { return [3]any{cpu, 100 * page, 1.0} }
	want := map[any][3]any{
		"10": {43.0, 180 * page, 3.0}, "13": alone(0), "20": alone(5), "21": alone(6), "30": alone(0), "31": alone(0),
		"40": alone(0), "41": alone(0), "50": alone(10),
	}
	for _, p := range all {
		p.began, p.busy = "5", p.busy+7000
		if p.pid == "50" {
			p.began, p.busy = "6", p.busy-7000
		}
		p.write(t, root)
	}
	h = metric.NewHost(root, began.Add(3*time.Second))
	if rows, err = w.programs(h); err != nil {
		t.Fatal(err)
	}
	got := map[any][3]any{}
	for _, row := range rows {
		got[row["pid"]] = [3]any{row["cpu"], row["memory"], row["parts"]}
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
	if first := rows[0]["pid"]; first != "10" {
		t.Errorf("%v is first, but the browser is the busiest", first)
	}
	// What was a while ago says nothing about now.
	if rows, err = w.programs(metric.NewHost(root, began.Add(time.Minute))); err != nil || rows[0]["cpu"] != 0.0 {
		t.Errorf("%v, %v", rows[0], err)
	}
	for first, want := range map[string][]string{"10": {"11", "12"}, "11": {"12"}, "12": nil, "20": nil, "50": nil, "99": nil} {
		if got := partsOf(h, first); !slices.Equal(got, want) {
			t.Errorf("the parts of %s are %v, not %v", first, got, want)
		}
	}
	if rows, err := w.programs(metric.NewHost(t.TempDir(), began)); err == nil {
		t.Errorf("a machine without processes has %v", rows)
	}
}

// The first look at a real machine is two, as one says nothing about how busy it is.
func TestProgramsOfThisMachine(t *testing.T) {
	var stop atomic.Bool
	defer stop.Store(true)
	go func() {
		for !stop.Load() {
			math.Sqrt(2)
		}
	}()
	rows, err := new(workload).programs(metric.NewHost("", time.Now()))
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range rows {
		if row["pid"] == strconv.Itoa(os.Getpid()) {
			if row["cpu"].(float64) < 5 || row["memory"].(float64) < 1<<20 {
				t.Errorf("this test, which is busy: %v", row)
			}
			return
		}
	}
	t.Error("this test isn't among them")
}

// The hundreds of processes of the kernel are one row. In a container the number of the first is another's.
func TestTheKernelIsOneProgram(t *testing.T) {
	for first, want := range map[string]map[any]any{
		"kthreadd": {"Linux kernel": 3.0, "bash": 1.0},
		"nginx":    {"nginx": 1.0, "kworker/0:1": 1.0, "ksoftirqd/0": 1.0, "bash": 1.0},
	} {
		root := t.TempDir()
		for _, p := range []aProcess{
			{pid: "2", name: first, parent: "0", job: "0"},
			{pid: "30", name: "kworker/0:1", parent: "2", job: "0"},
			{pid: "31", name: "ksoftirqd/0", parent: "2", job: "0"},
			{pid: "40", name: "bash", parent: "1", job: "40"},
		} {
			p.began = "5"
			p.write(t, root)
		}
		rows, err := new(workload).programs(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		got := map[any]any{}
		for _, row := range rows {
			got[row["name"]] = row["parts"]
		}
		if !maps.Equal(got, want) {
			t.Errorf("%s: %v, not %v", first, got, want)
		}
	}
}

// Wine starts all processes of a Windows program alike. Only those that say so are parts of another.
func TestWindowsPrograms(t *testing.T) {
	root := t.TempDir()
	const shop, game = `C:\Shop\Shop.exe`, `C:\Shop\Game.exe`
	for _, p := range []aProcess{
		{pid: "9", name: "pv-adverb", parent: "1", exe: "/pv-adverb", line: "pv-adverb"},
		{pid: "10", name: "CrBrowserMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--from-launcher"},
		{pid: "11", name: "CrGpuMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--type=gpu-process"},
		{pid: "12", name: "CrRendererMain", parent: "9", exe: "/wine-preloader", line: shop + "\x00--log\x00--type=renderer"},
		{pid: "13", name: "Game.exe", parent: "9", exe: "/wine64-preloader", line: game + "\x00-login"},
		{pid: "14", name: "Game.exe", parent: "9", exe: "/wine64-preloader", line: game}, // opened twice
		{pid: "15", name: "CrGpuMain", parent: "9", exe: "/wine64-preloader", line: game + "\x00--type=gpu-process"},
		{pid: "16", name: "CrGpuMain", parent: "8", exe: "/wine-preloader", line: shop + "\x00--type=gpu-process"}, // of another Wine
		{pid: "17", name: "odd", parent: "9", exe: "/odd", line: shop + "\x00--type=gpu-process"},                  // not of Wine
	} {
		p.job, p.began = p.pid, "5"
		p.write(t, root)
	}
	h := metric.NewHost(root, time.Now())
	rows, err := new(workload).programs(h)
	if err != nil {
		t.Fatal(err)
	}
	got := map[any]string{}
	for _, row := range rows {
		got[row["pid"]] = fmt.Sprint(row["name"], " ", row["parts"])
	}
	want := map[any]string{
		"9": "pv-adverb 1", "10": "Shop.exe 3", "13": "Game.exe 1", "14": "Game.exe 1", "15": "Game.exe 1", "16": "Shop.exe 1", "17": "odd 1",
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
	for first, want := range map[string][]string{"10": {"11", "12"}, "11": nil, "13": nil, "9": nil} {
		if got := partsOf(h, first); !slices.Equal(got, want) {
			t.Errorf("the parts of %s are %v, not %v", first, got, want)
		}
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

// Several terminals of one name are told apart by where they are.
func TestLikeProgramsHaveTheirFolder(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	in := map[string]string{"1": h.Home("Work/a"), "2": h.Home(""), "3": "/srv/b (deleted)", "4": "/x", "5": "/y", "6": "/y", "7": "/z"}
	var rows []metric.Row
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
		rows = append(rows, metric.Row{"pid": pid, "name": "x" + pid, "app": name, "own": pid != "7"})
	}
	tellApart(h, rows)
	got := map[any]any{}
	for _, row := range rows {
		if folder, ok := row["folder"]; ok {
			got[row["pid"]] = folder
		}
	}
	if want := map[any]any{"1": "~/Work/a", "2": "~", "3": "/srv/b"}; !reflect.DeepEqual(got, want) {
		t.Errorf("%v, not %v", got, want)
	}
}

func TestOwner(t *testing.T) {
	root := t.TempDir()
	for name, text := range map[string]string{
		"etc/passwd":    "root:x:0:0::/root:/bin/sh\nsystemd-resolve:x:974:974::/:/bin/nologin\nsystemd-timesync:x:973:973::/:/bin/nologin\n",
		"proc/5/status": "Name:\tresolved\nUid:\t974\t974\t974\t974\n",
		"proc/6/status": "Name:\tnobody knows\nUid:\t61000\t61000\t61000\t61000\n",
	} {
		file := filepath.Join(root, name)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for pid, want := range map[string]string{"5": "systemd-resolve", "6": "account 61000", "7": ""} {
		if got := owner(h, pid); got != want {
			t.Errorf("process %s is of %q, not %q", pid, got, want)
		}
	}
}

// What takes the most memory may be idle, and is listed all the same.
func TestBusiestHasTheHeaviest(t *testing.T) {
	var all []metric.Row
	for i := range 60 {
		memory := 1.0
		if i == 50 || i == 3 {
			memory = 100
		}
		all = append(all, metric.Row{"pid": fmt.Sprint(i), "memory": memory + float64(60-i)/100})
	}
	got := busiest(all, 40, 5)
	if len(got) != 41 || got[40]["pid"] != "50" || got[0]["pid"] != "0" {
		t.Errorf("%d rows, the last is %v", len(got), got[len(got)-1])
	}
	if got := busiest(all[:7], 40, 5); len(got) != 7 {
		t.Errorf("%d of 7", len(got))
	}
}
