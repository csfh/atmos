package metrics

import (
	"fmt"
	"maps"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strconv"
	"sync/atomic"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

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

// What takes the most memory may be idle, and is listed all the same.
func TestBusiestHasTheHeaviest(t *testing.T) {
	var all []*program
	for i := range 60 {
		memory := 1.0
		if i == 50 || i == 3 {
			memory = 100
		}
		all = append(all, &program{pid: fmt.Sprint(i), memory: memory + float64(60-i)/100})
	}
	got := busiest(all, 40, 5)
	if len(got) != 41 || got[40].pid != "50" || got[0].pid != "0" {
		t.Errorf("%d rows, the last is %v", len(got), got[len(got)-1])
	}
	if got := busiest(all[:7], 40, 5); len(got) != 7 {
		t.Errorf("%d of 7", len(got))
	}
}

// A program is what its service says, the user's own or one of the system, which may have one of the same name.
func TestWhatTheServiceOfAProgramSays(t *testing.T) {
	root := t.TempDir()
	const user = "0::/user.slice/user-1000.slice/user@1000.service/"
	for file, text := range map[string]string{
		"usr/lib/systemd/system/fwupd.service": "[Unit]\nDescription=Firmware update daemon\n",
		"usr/lib/systemd/user/fwupd.service":   "[Unit]\nDescription=Another one\n",
		"usr/lib/systemd/system/vpn@.service":  "[Unit]\nDescription=The VPN\n",
		"usr/lib/systemd/user/wm@.service":     "[Unit]\nDescription=Main service for %I\n",
		"proc/1/cgroup":                        "0::/system.slice/fwupd.service\n",
		"proc/2/cgroup":                        user + "app.slice/fwupd.service\n",
		"proc/3/cgroup":                        "0::/system.slice/system-vpn.slice/vpn@home.service\n",
		"proc/4/cgroup":                        user + "session.slice/wm@hyprland.desktop.service\n",
		"proc/5/cgroup":                        user + "app.slice/app-foot-7.scope\n",
		"proc/6/cgroup":                        "0::/init.scope\n",
		"proc/7/cgroup":                        "0::/system.slice/gone.service\n",
	} {
		file = filepath.Join(root, file)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h, w := metric.NewHost(root, time.Now()), new(workload)
	want := map[string]string{"1": "Firmware update daemon", "2": "Another one", "3": "The VPN", "4": "", "5": "", "6": "", "7": "", "8": ""}
	for range 2 { // and once more from memory
		for pid, about := range want {
			if got := w.serviceAbout(h, pid); got != about {
				t.Errorf("%s: %q, not %q", pid, got, about)
			}
		}
	}
}
