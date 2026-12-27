package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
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

// A path may be typed, where the desktop has no dialog for files.
func TestAFileIsNamedWhole(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	for typed, want := range map[string]string{"~/a.png": h.Home("a.png"), "/data/a b.png": "/data/a b.png", "a.png": "", "~": "", "": ""} {
		if file, err := chosen(h, typed); file != want || (err == nil) != (want != "") {
			t.Errorf("%q is %q, %v", typed, file, err)
		}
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
