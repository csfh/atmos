package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

type args = map[string]any

// change is a setting and its new value, or an action and what it is given.
type change struct {
	Set, Run string
	To       any
	With     args
}

// tried are the changes in testdata/changes.json, one after another but each on a fresh machine. testdata/changes.txt
// has what each of them does: the commands it runs and the files it leaves different, or why it is refused. The last
// ones must be, before anything runs. tests/command/ways.rs makes them by each way that leads to atmosd.
func tried(t *testing.T) []change {
	data, err := os.ReadFile("testdata/changes.json")
	if err != nil {
		t.Fatal(err)
	}
	var all []change
	if err := json.Unmarshal(data, &all); err != nil {
		t.Fatal(err)
	}
	return all
}

// effect is what an action says that it changes, and whether it says anything. It is asked before the action runs.
func effect(h *metric.Host, name string, given args) (does metric.Effect, says bool, err error) {
	for _, a := range metric.Actions() {
		if a.Name == name && a.Changes != nil {
			does, err = a.Changes(h, metric.Args(given))
			return does, true, err
		}
	}
	return does, false, nil
}

func toldOf(does metric.Effect) string {
	said := does.Of
	if does.OfCalled != "" {
		said += " (" + strings.TrimSpace(does.What+" "+does.OfCalled) + ")"
	}
	if does.Was != "" || does.Now != "" {
		said += ": " + does.Was + " → " + does.Now
	}
	if does.Called != nil {
		said += ", called " + does.Called(does.Was) + " → " + does.Called(does.Now)
	}
	if does.Trial {
		said += " (on trial)"
	}
	return said
}

func TestEveryChangeDoesWhatItShould(t *testing.T) {
	var out strings.Builder
	covered := map[string]bool{}
	for _, c := range tried(t) {
		name := c.Set + c.Run
		covered[name] = true
		root := machine(t, "before", "given")
		was := t.TempDir()
		if msg, err := exec.Command("cp", "-a", root+"/.", was).CombinedOutput(); err != nil {
			t.Fatalf("%s", msg)
		}
		h := metric.NewHost(root, time.Date(2026, 12, 22, 12, 0, 0, 0, time.UTC))
		var said string
		var err error
		var to any
		if c.Run != "" {
			to = c.With
			said, err = h.Act(name, c.With)
		} else {
			to = c.To
			err = h.Change(name, c.To)
		}
		show := strings.NewReplacer(root, "")
		out.WriteString("## " + name + " " + strings.TrimPrefix(strings.ReplaceAll(show.Replace(fmt.Sprint(to)), "\n", " "), "map") + "\n")
		if err != nil {
			out.WriteString("refused: " + show.Replace(err.Error()) + "\n")
			if about := metric.Subject(err); about != "" {
				out.WriteString("about: " + about + "\n")
				if _, given := c.With[about]; !given && (c.Run != "" || about != "value") {
					t.Errorf("%s wasn't given a %s", name, about)
				}
			}
		}
		if c.Run != "" && err == nil {
			does, says, refused := effect(metric.NewHost(was, h.Now), name, c.With)
			if refused != nil {
				t.Errorf("%s does it all the same: %v", name, refused)
			}
			if says {
				out.WriteString("changes: " + toldOf(does) + "\n")
			}
			if does.Undo != nil {
				with := strings.TrimPrefix(show.Replace(fmt.Sprint(does.Undo.With)), "map")
				out.WriteString(strings.TrimSpace("undo: "+does.Undo.Name+" "+with+" "+does.Undo.Former) + "\n")
			}
			for _, secret := range []string{"password", "value"} {
				if text, _ := c.With[secret].(string); text != "" && (!does.Secret || strings.Contains(toldOf(does), text)) {
					t.Errorf("%s doesn't keep the %s to itself", name, secret)
				}
			}
		}
		if said != "" {
			out.WriteString("says: " + show.Replace(said) + "\n")
		}
		missed, would := h.Told()
		if would != nil {
			out.WriteString("would change: " + strings.Join(would, ", ") + "\n")
		}
		for _, missed := range missed {
			out.WriteString("missed: " + strings.Join(missed.Names, ", ") + ": " + missed.Reason + "\n")
		}
		for _, line := range h.Did() {
			if strings.HasPrefix(line, "  <") {
				out.WriteString(line + "\n")
			} else if line != "" {
				out.WriteString("$ " + line + "\n")
			}
		}
		diff, _ := exec.Command("diff", "-rNU0", "--no-dereference", "--exclude=did", was, root).Output()
		for l := range strings.Lines(string(diff)) {
			switch {
			case strings.HasPrefix(l, "diff "):
				name := strings.TrimSpace(l[strings.LastIndex(l, root)+len(root):])
				if whole, err := strconv.Unquote(`"` + name); err == nil { // one with a space or an umlaut
					name = whole
				}
				out.WriteString(name + "\n")
			case strings.HasPrefix(l, "--- "), strings.HasPrefix(l, "+++ "), strings.HasPrefix(l, "@@"):
			default:
				out.WriteString("  " + l)
			}
		}
		out.WriteString("\n")
	}
	for _, m := range metric.All() {
		if m.Write != nil && !covered[m.Name] {
			t.Errorf("%s can be changed, and no test does", m.Name)
		}
	}
	for _, a := range metric.Actions() {
		if !covered[a.Name] {
			t.Errorf("no test runs %s", a.Name)
		}
	}
	const file = "testdata/changes.txt"
	if *update {
		if err := os.WriteFile(file, []byte(out.String()), 0o644); err != nil {
			t.Fatal(err)
		}
		return
	}
	want, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	a, b := strings.Split(string(want), "\n## "), strings.Split(out.String(), "\n## ")
	for _, block := range b {
		if !slices.Contains(a, block) {
			t.Errorf("this is not what %s says:\n%s", file, block)
		}
	}
	if len(a) != len(b) {
		t.Errorf("%s has %d changes, and %d were tried", file, len(a), len(b))
	}
}

func TestOneKernelLineChanges(t *testing.T) {
	had := "# Written by Atmos.\nvm.swappiness = 10\nvm.dirty_ratio = 5\n"
	want := "# Written by Atmos.\nvm.swappiness = 20\nvm.dirty_ratio = 5\n"
	if got := withKernelLine(had, "vm.swappiness", "20"); got != want {
		t.Errorf("got %q", got)
	}
	if got := withKernelLine(had, "vm.dirty_ratio", ""); got != "# Written by Atmos.\nvm.swappiness = 10\n" {
		t.Errorf("without it: %q", got)
	}
}

// Of two files with the same setting the one that is later in the alphabet counts at the next start.
func TestKernelFileIsReadLast(t *testing.T) {
	for _, other := range []string{"99-omarchy-sysctl.conf", "99-omarchy-desktop.conf", "99-sysctl.conf", "my-own.conf"} {
		if filepath.Base(kernelFile) < other {
			t.Errorf("%s has the last word over %s", other, kernelFile)
		}
	}
}

// What the file had under its first name goes with it.
func TestKernelFileMoves(t *testing.T) {
	root := t.TempDir()
	early := filepath.Join(root, kernelEarly)
	if err := os.MkdirAll(filepath.Dir(early), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(early, []byte("# Written by Atmos.\nvm.swappiness = 10\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	if text, err := kernelText(h); err != nil || !strings.Contains(text, "vm.swappiness = 10") {
		t.Errorf("it begins with %q, %v", text, err)
	}
	if err := setKernel(h, "vm/vfs_cache_pressure", "50"); err != nil {
		t.Fatal(err)
	}
	did := strings.Join(h.Did(), "\n")
	if !strings.Contains(did, `rm -f "$2"`) || !strings.HasSuffix(did, " "+kernelFile+" "+kernelEarly+"\n  < # Written by Atmos.\n  < vm.swappiness = 10\n  < vm.vfs_cache_pressure = 50") {
		t.Errorf("the early one stays: %s", did)
	}
}

// A wallpaper is copied once, and never over another one.
func TestAWallpaperReplacesNone(t *testing.T) {
	root := machine(t, "before")
	put := func(path, text string) {
		_ = os.MkdirAll(filepath.Dir(root+path), 0o755)
		if err := os.WriteFile(root+path, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	add := func(file string) {
		if _, err := h.Act("appearance.add_wallpaper", args{"file": file}); err != nil {
			t.Fatalf("%s: %v", file, err)
		}
	}
	own := "/home/user/.config/omarchy/backgrounds/tokyo-night/"
	put("/data/a/SEA.JPG", "\xff\xd8\xff one")
	put("/data/b/SEA.JPG", "\xff\xd8\xff two")
	put("/data/waves.mp4", "\x00\x00\x00\x20ftypisom")
	put("/data/waves.webm", "\x1a\x45\xdf\xa3 waves")
	for _, file := range []string{"/data/a/SEA.JPG", "/data/b/SEA.JPG", "/data/a/SEA.JPG", "/data/b/SEA.JPG", "/data/waves.mp4", "/data/waves.webm", own + "SEA.JPG"} {
		add(file)
	}
	names, err := h.List(own)
	if want := []string{"SEA-2.JPG", "SEA.JPG", "my_dog.jpg", "waves.mp4", "waves.webm"}; err != nil || !slices.Equal(names, want) {
		t.Errorf("%v %v", names, err)
	}
	if text, _ := h.Text(own + "SEA.JPG"); text != "\xff\xd8\xff one" {
		t.Errorf("the first one became %q", text)
	}
	if text, _ := h.Text(own + "SEA-2.JPG"); text != "\xff\xd8\xff two" {
		t.Errorf("the second one is %q", text)
	}
}

// The wallpaper that is shown goes only once another one is.
func TestAShownWallpaperIsReplacedFirst(t *testing.T) {
	defer func(was time.Duration) { switching = was }(switching)
	switching = 200 * time.Millisecond
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	dog := "/home/user/.config/omarchy/backgrounds/tokyo-night/my_dog.jpg"
	link := root + "/home/user/.local/state/omarchy/current/background"
	show := func(file string) {
		if err := errors.Join(os.Remove(link), os.Symlink(file, link)); err != nil {
			t.Error(err)
		}
	}
	trashed := func() bool {
		return slices.ContainsFunc(h.Did(), func(line string) bool { return strings.HasPrefix(line, "gio trash") })
	}
	sea, err := os.Readlink(link)
	if err != nil {
		t.Fatal(err)
	}
	show(root + dog)
	remove := args{"file": dog}
	if _, err := h.Act("appearance.remove_wallpaper", remove); err == nil || trashed() {
		t.Fatalf("removed while it is shown: %v", err)
	}
	switching = 10 * time.Second
	time.AfterFunc(100*time.Millisecond, func() { show(sea) })
	if _, err := h.Act("appearance.remove_wallpaper", remove); err != nil || !trashed() {
		t.Fatalf("not removed: %v", err)
	}
	if set := h.Did()[0]; !strings.HasSuffix(set, "/1-the-sea.png") {
		t.Errorf("shows something else instead: %s", set)
	}
}

// A path may be typed, where the desktop has no dialog for files.
func TestAFileIsNamedWhole(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	for typed, want := range map[string]string{"~/a.png": h.Home("a.png"), "/data/a b.png": "/data/a b.png", "a.png": "", "~": "", "": ""} {
		if file, err := chosen(h, typed); file != want || (err == nil) != (want != "") {
			t.Errorf("%q is %q, %v", typed, file, err)
		}
	}
}

// Of two displays of one model the log, and the bar that asks whether to keep a change, say which.
func TestTwinDisplaysAreToldApart(t *testing.T) {
	root := t.TempDir()
	twin := `"make": "Dell Inc.", "model": "U2720Q", "width": 3840, "height": 2160, "scale": 1.5`
	said := `{"monitors all": [{"name": "eDP-1"}, {"name": "DP-1", ` + twin + `}, {"name": "DP-2", ` + twin + `}]}`
	if err := os.WriteFile(filepath.Join(root, "hyprland.json"), []byte(said), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	for want, c := range map[string]struct {
		action string
		given  args
	}{
		"Dell U2720Q (DP-2): 1.5 → 2, called 1.5× → 2× (on trial)": {"displays.set_scale", args{"display": "DP-2", "scale": "2"}},
		"Dell U2720Q (DP-1):  → 40%":                               {"displays.set_brightness", args{"display": "DP-1", "brightness": 40.0}},
		"Built-in display:  → 40%":                                 {"displays.set_brightness", args{"display": "eDP-1", "brightness": 40.0}},
		"DP-9:  → 40%":                                             {"displays.set_brightness", args{"display": "DP-9", "brightness": 40.0}},
		"Workspace 3:  → Dell U2720Q (DP-2)":                       {"workspaces.assign", args{"workspace": "3", "display": "DP-2", "persistent": false}},
	} {
		if does, _, _ := effect(h, c.action, c.given); toldOf(does) != want {
			t.Errorf("%q, not %q", toldOf(does), want)
		}
	}
}

// All that a file or a profile changes is put back at once, and nothing else is changed by that.
func TestSettingsArePutBack(t *testing.T) {
	root := machine(t, "before")
	now := func() map[string]any { return settingsNow(metric.NewHost(root, time.Now())) }
	file := filepath.Join(root, "data", "other.md")
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	text := omafileStart + `{"bar.height": 41, "idle.lock": 1200, "idle.dim": 60}` + omafileEnd
	if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	was := now()
	e := metric.NewEngine(metric.All(), root, nil)
	if done, err := e.Do("omafile.use", args{"file": "/data/other.md", "check": true}); err != nil || done.Change != nil || !slices.Contains(done.Would, "bar.height") {
		t.Fatalf("only looking: %v, %v", done, err)
	}
	done, err := e.Do("omafile.use", args{"file": "/data/other.md", "check": false})
	if err != nil || done.Said != "3 settings changed." || fmt.Sprint(done.Change["settings"]) != "[bar.height idle.dim idle.lock]" {
		t.Fatalf("%v, %v", done, err)
	}
	// What somebody changes since stays.
	if _, err := e.Set("bar.width", 44.0); err != nil {
		t.Fatal(err)
	}
	was["bar.width"] = 44.0
	if done, err := e.Undo(done.Change["id"].(string)); err != nil || done.Said != "" {
		t.Fatalf("%v, %v", done, err)
	}
	if now := now(); !maps.Equal(now, was) {
		for name := range was {
			if now[name] != was[name] {
				t.Errorf("%s is %v, not %v", name, now[name], was[name])
			}
		}
	}
}

// Undoing a change of a setting gives it the value that was read before. Each takes that, also one that nobody could
// choose, such as a volume of 125 %.
func TestEverySettingCanBePutBack(t *testing.T) {
	put := 0
	for _, c := range tried(t) {
		if c.Set == "" {
			continue
		}
		h := metric.NewHost(machine(t, "before", "given"), time.Now())
		was, err := h.Value(c.Set)
		if err != nil || h.Change(c.Set, c.To) != nil {
			continue // it isn't there, or that is no value for it
		}
		put++
		before := h.Did()
		if err := h.PutBack(metric.Left{Back: metric.Step{Name: c.Set, Value: was}}); err != nil {
			t.Errorf("%s can't be %v again: %v", c.Set, was, err)
		}
		// Commands do nothing on a made-up machine.
		if now, err := h.Value(c.Set); now != was && slices.Equal(h.Did(), before) {
			t.Errorf("%s is %v, not %v: %v", c.Set, now, was, err)
		}
	}
	if put < 150 {
		t.Errorf("only %d were put back", put)
	}
}

// The time zone is the one that is set now, not the one that atmosd was started in.
func TestChangesAreDated(t *testing.T) {
	root := t.TempDir()
	at := float64(time.Date(2026, 1, 5, 23, 30, 0, 0, time.UTC).UnixMilli())
	when := func() any {
		rows := []metric.Row{{"at": at}}
		dated(metric.NewHost(root, time.Now()), rows)
		return rows[0]["when"]
	}
	if got := when(); got != "Mon 5 Jan 2026, 23:30" {
		t.Errorf("without a time zone: %v", got)
	}
	zone, err := os.ReadFile("/usr/share/zoneinfo/Asia/Tokyo")
	if err != nil {
		t.Skip("no time zones here")
	}
	if err := errors.Join(os.MkdirAll(filepath.Join(root, "etc"), 0o755), os.WriteFile(filepath.Join(root, "etc/localtime"), zone, 0o644)); err != nil {
		t.Fatal(err)
	}
	if got := when(); got != "Tue 6 Jan 2026, 08:30" {
		t.Errorf("in Tokyo: %v", got)
	}
}
