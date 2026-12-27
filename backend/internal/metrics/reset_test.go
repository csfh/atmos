package metrics

import (
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestOnlyMarkedBlocksAreTakenOut(t *testing.T) {
	for _, c := range []struct {
		text, rest string
		names      []string
	}{
		{"a\n\n-- atmos:look begin\nx\n-- atmos:look end\n\nb\n\n\nc\n# atmos:env begin\ny\n# atmos:env end\n", "a\n\nb\n\n\nc\n", []string{"look", "env"}},
		// Mentions of Atmos that aren't marks, and a file without a last newline, stay as they are.
		{"-- see atmos:look begin\nlocal atmos = 1  \n\n\n-- atmos:look end", "-- see atmos:look begin\nlocal atmos = 1  \n\n\n-- atmos:look end", nil},
		{"-- atmos:look begin\nx\n-- atmos:look end", "", []string{"look"}},
		{
			"-- Settings changed in Atmos.\nhl.config({ a = 1 }) -- atmos:general.a\nmine() -- see atmos:a\n",
			"-- Settings changed in Atmos.\nmine() -- see atmos:a\n", []string{"general.a"},
		},
	} {
		if rest, names, err := unmarked("f", c.text); err != nil || rest != c.rest || !reflect.DeepEqual(names, c.names) {
			t.Errorf("%q: %q, %q, %v", c.text, rest, names, err)
		}
	}
	for _, open := range []string{"a\n-- atmos:look begin\nmine\n", "-- atmos:look begin\n-- atmos:input end\n"} {
		if _, _, err := unmarked("f", open); err == nil {
			t.Errorf("%q has no end", open)
		}
	}
}

func TestWhatNeedsAPasswordIsUndoneInOneGo(t *testing.T) {
	run := func(files ...rootFile) (string, error) {
		args := []string{"-c", undoAll(files), "sh"}
		for _, f := range files {
			args = append(args, f.path)
		}
		out, err := exec.Command("sh", args...).Output()
		return string(out), err
	}
	if out, err := run(rootFile{path: "/a b", undo: `echo "$1" && false`}, rootFile{path: "/c", undo: `echo "$1"`}); out != "/a b\n/c\n" || err == nil {
		t.Errorf("%q, %v", out, err)
	}
	if out, err := run(rootFile{undo: "true"}); out != "" || err != nil {
		t.Errorf("%q, %v", out, err)
	}
}

// Only what is Atmos's goes, and a file that it can't make sense of stops all of it.
func TestResetTakesBackOnlyWhatIsAtmoss(t *testing.T) {
	root := t.TempDir()
	at := func(path string) string { return filepath.Join(root, "home/user", path) }
	put := func(path, text string) {
		t.Helper()
		if err := os.MkdirAll(filepath.Dir(at(path)), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(at(path), []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	read := func(path string) string { text, _ := os.ReadFile(at(path)); return string(text) }
	files := func() []string {
		var all []string
		_ = filepath.WalkDir(at(".config"), func(path string, d fs.DirEntry, err error) error {
			if err == nil && !d.IsDir() {
				rel, _ := filepath.Rel(at(".config"), path)
				all = append(all, rel)
			}
			return nil
		})
		return all
	}
	reset := func() (string, error) {
		done, err := metric.NewEngine(metric.All(), root, nil).Do("atmos.reset", nil)
		return done.Said, err
	}
	plan := func() string {
		rows, err := metric.NewHost(root, time.Now()).Value("atmos.reset_plan")
		if err != nil {
			t.Fatal(err)
		}
		var all []string
		for _, row := range rows.([]metric.Row) {
			all = append(all, row["id"].(string)+": "+row["does"].(string))
		}
		return strings.Join(all, "\n")
	}
	if said, err := reset(); err != nil || said != "There is nothing to reset." {
		t.Fatalf("%q, %v", said, err)
	}

	block := func(name string) string {
		return "-- atmos:" + name + " begin\nhl.config({})\n-- atmos:" + name + " end\n"
	}
	const main = "require(\"hypr.atmos_layout\")\nrequire(\"default.hypr.omarchy\")\nrequire(\"hypr.atmos\")\nrequire(\"mine\")\n"
	const window = "-- Tile it.\no.window(\"dev.csfh.atmos\", { tile = true })\n\n"
	put(".config/hypr/hyprland.lua", main)
	put(".config/hypr/atmos.lua", window+block("workspaces"))
	put(".config/hypr/atmos_layout.lua", "-- layout\n")
	put("dotfiles/input.lua", "-- mine\n\n"+block("input")) // as a dotfile manager keeps it
	if err := os.Symlink(at("dotfiles/input.lua"), at(".config/hypr/input.lua")); err != nil {
		t.Fatal(err)
	}
	put(".config/hypr/bindings.lua", "mine()\n")
	put(".config/environment.d/10-atmos.conf", "# atmos:env begin\nA=1\n# atmos:env end\n")
	put(".config/atmos/settings.json", "{\"volume\": 1}")
	put(".config/hypr/input.lua.atmos.lock", "")
	put(".config/hypr/notes.atmos.lock", "mine")
	put(".local/state/omarchy/toggles/hypr/gaps.lua.atmos.lock", "")
	put(".local/state/atmos/history.db", "history")

	put(".config/hypr/looknfeel.lua", "-- atmos:look begin\nmine()\n")
	if _, err := reset(); err == nil || !strings.Contains(err.Error(), "looknfeel.lua") {
		t.Errorf("it went on: %v", err)
	}
	if read(".config/hypr/hyprland.lua") != main {
		t.Error("something was changed all the same")
	}
	if err := os.Remove(at(".config/hypr/looknfeel.lua")); err != nil {
		t.Fatal(err)
	}

	if plan := plan(); !strings.HasPrefix(plan, "/home/user/.config/hypr/hyprland.lua: stop loading the Atmos files\n") ||
		!strings.Contains(plan, "/home/user/.config/hypr/input.lua: remove the Atmos settings for input\n") {
		t.Error(plan)
	}
	said, err := reset()
	if err != nil {
		t.Fatal(err)
	}
	if left := files(); !slices.Equal(left, []string{"hypr/bindings.lua", "hypr/hyprland.lua", "hypr/input.lua", "hypr/notes.atmos.lock"}) {
		t.Errorf("%q", left)
	}
	if text := read(".config/hypr/hyprland.lua"); text != "require(\"default.hypr.omarchy\")\nrequire(\"mine\")\n" {
		t.Error(text)
	}
	if text := read("dotfiles/input.lua"); text != "-- mine\n" {
		t.Error(text)
	}
	if info, err := os.Lstat(at(".config/hypr/input.lua")); err != nil || info.Mode()&fs.ModeSymlink == 0 {
		t.Error("the link is a file now")
	}
	if files, _ := filepath.Glob(at(".local/state/omarchy/toggles/hypr/*")); files != nil {
		t.Error(files)
	}
	if read(".local/state/atmos/history.db") != "history" {
		t.Error("the history is gone")
	}
	_, folder, _ := strings.Cut(said, "A copy of the files is in ~/")
	folder = strings.TrimSuffix(folder, ".")
	if read(folder+"/.config/hypr/hyprland.lua") != main || !strings.Contains(read(folder+"/.config/hypr/atmos.lua"), "workspaces begin") {
		t.Errorf("the copy isn't whole: %q", said)
	}
	if info, err := os.Stat(at(folder)); err != nil || info.Mode().Perm() != 0o700 {
		t.Error("anybody can read the copy")
	}
	if plan := plan(); plan != "" {
		t.Error(plan)
	}

	// What this Atmos writes.
	put(".config/hypr/hyprland.lua", "require(\"mine\")\n\nrequire(\"hypr.atmos\")\n")
	put(".config/hypr/atmos.lua", hyprHeader+"hl.config({ general = { gaps_in = 5 } }) -- atmos:general.gaps_in\n")
	put(".config/atmos/window.json", "{}")
	put(".config/atmos/atmosd.json", "{}")
	put(".config/atmos/profiles/evening.json", "{}")
	put(".config/autostart/mine.desktop", "[Desktop Entry]\n")
	put(".config/autostart/theirs.desktop", "[Desktop Entry]\nX-Atmos=true\nHidden=true\n")
	put(".config/systemd/user/atmos-updates.timer", reminderTimer)
	put(".config/systemd/user/atmos-updates.service", reminderService)
	if _, err := reset(); err != nil {
		t.Fatal(err)
	}
	if text := read(".config/hypr/hyprland.lua"); text != "require(\"mine\")\n" {
		t.Error(text)
	}
	if left := files(); !slices.Equal(left, []string{"autostart/mine.desktop", "hypr/bindings.lua", "hypr/hyprland.lua", "hypr/input.lua", "hypr/notes.atmos.lock"}) {
		t.Errorf("%q", left)
	}
	if _, err := os.Stat(at(".config/atmos")); err == nil {
		t.Error("an empty folder is left")
	}
	if did, _ := os.ReadFile(filepath.Join(root, "did")); !strings.Contains(string(did), "disable --now atmos-updates.timer") {
		t.Errorf("%s", did)
	}

	// Lines that the user added to atmos.lua keep it, and keep it loaded.
	put(".config/hypr/hyprland.lua", main)
	put(".config/hypr/atmos.lua", window+"mine()\n\n"+block("windows"))
	if _, err := reset(); err != nil {
		t.Fatal(err)
	}
	if read(".config/hypr/atmos.lua") != window+"mine()\n" || !strings.Contains(read(".config/hypr/hyprland.lua"), "require(\"hypr.atmos\")\n") {
		t.Error(read(".config/hypr/atmos.lua"), read(".config/hypr/hyprland.lua"))
	}
}

// Each thing goes back to what it was at first, unless somebody else has changed it since or it can't be reached.
func TestResetPutsSettingsBack(t *testing.T) {
	root := machine(t, "before")
	for _, file := range []string{rootFiles[0].path, deviceRules} {
		if err := os.Remove(filepath.Join(root, file)); err != nil && !os.IsNotExist(err) {
			t.Fatal(err)
		}
	}
	e := metric.NewEngine(metric.All(), root, nil)
	value := func(name string) any {
		t.Helper()
		v, err := metric.NewHost(root, time.Now()).Value(name)
		if err != nil {
			t.Fatal(err)
		}
		return v
	}
	set := func(name string, to any) {
		t.Helper()
		if _, err := e.Set(name, to); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
	}
	width, lock := value("bar.width"), value("idle.lock")
	set("bar.width", 40.0)
	set("bar.width", 44.0)
	set("bar.height", 32.0)
	set("idle.lock", 900.0)
	set("idle.dim", 120.0)
	// Somebody has changed this one since.
	shell := filepath.Join(root, "home/user/.config/omarchy/shell.toml")
	text, err := os.ReadFile(shell)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(shell, []byte(strings.Replace(string(text), "32", "46", 1)), 0o644); err != nil {
		t.Fatal(err)
	}
	if value("bar.height") != 46.0 {
		t.Fatal(value("bar.height"))
	}
	go e.Run(t.Context())
	plan, err := e.Get(t.Context(), []string{"atmos.reset_plan"})
	if err != nil {
		t.Fatal(err)
	}
	planned := map[any]string{}
	for _, row := range plan[0].Rows {
		if row["name"] != nil {
			planned[row["id"]] = row["now"].(string) + " → " + row["was"].(string)
		}
	}
	if _, theirs := planned["bar.height"]; theirs || planned["bar.width"] != "44 → 34" || planned["agents.connect Claude Code"] != "On → Off" {
		t.Error(planned)
	}
	if _, err := e.Do("atmos.reset", nil); err != nil {
		t.Fatal(err)
	}
	if value("bar.width") != width || value("idle.lock") != lock || value("bar.height") != 46.0 {
		t.Error(value("bar.width"), value("idle.lock"), value("bar.height"))
	}
	if did, _ := os.ReadFile(filepath.Join(root, "did")); !strings.Contains(string(did), "claude mcp remove --scope user atmos") {
		t.Errorf("%s", did)
	}
	// What was put back is no longer there to be undone. The rest is.
	if done, err := e.Undo(""); err == nil && done.Change["name"] != "bar.height" {
		t.Errorf("%v, %v", done, err)
	}
}
