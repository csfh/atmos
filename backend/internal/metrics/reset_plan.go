package metrics

import (
	"maps"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "atmos.reset_plan", On: Every(10 * time.Second), Key: "id",
		Columns: []Column{
			TextColumn("id"),
			// A setting or an action, as in the list of changes: it goes from what is now to what was.
			TextColumn("name").Optional(), TextColumn("of").Optional(), TextColumn("of_called").Optional(), TextColumn("what").Optional(),
			TextColumn("was").Optional(), TextColumn("now").Optional(), TextColumn("was_called").Optional(), TextColumn("now_called").Optional(),
			// Or a file, and what happens to it.
			TextColumn("file").Optional(), TextColumn("does").Optional(),
			// Whether it takes the password, and why it can't be done.
			FlagColumn("password").Optional(), TextColumn("why_not").Optional(),
		},
		Read: func(h *Host) ([]Row, error) {
			plan, err := planReset(h)
			return plan.rows(), err
		},
	})
}

// reset is what there is to take back.
type reset struct {
	left   []Left
	files  []fileChange
	locks  []string
	rooted []rootFile
}

// fileChange is what becomes of a file. Without a text it goes.
type fileChange struct{ path, does, text string }

// rootFile is one that only an administrator can take away.
type rootFile struct {
	path string
	// holds are the settings and the actions that it is for, which then needn't be put back one by one.
	holds []string
	// undo is a script that gets the path as $1.
	undo string
}

var kernelSettings = slices.Sorted(maps.Keys(kernelLevels))

var rootFiles = []rootFile{
	// What the system's own files say counts again, and what they don't mention stays until a restart.
	{kernelFile, kernelSettings, `rm -f "$1" && sysctl -q --system`},
	{kernelEarly, kernelSettings, `rm -f "$1" && sysctl -q --system`},
	// Devices stay as they are until a restart, or until they are plugged in again.
	{deviceRules, []string{"power.light", "graphics.set", "hardware.set_usb"}, `rm -f "$1" && udevadm control --reload`},
	{boostRule, []string{"power.boost"}, `rm -f "$1" && echo 1 > ` + boostFile},
	{logSize.ours(), []string{"disks.log_size"}, `rm -f "$1" && ` + strings.Join(logSize.then, " ")},
	{secureNames.ours(), []string{"network.dns_over_tls"}, `rm -f "$1" && ` + strings.Join(secureNames.then, " ")},
	// Counts from the next start, as it did when it was set.
	{swapFormat.ours(), []string{"memory.swap_compression"}, `rm -f "$1"`},
	{updateScript, []string{"system.automatic_updates"}, `"$1" remove`},
}

// passing is what is only for the moment or about Atmos itself, and connections to agents, which are ended whoever
// made them.
var passing = []string{
	"network.vpn", "audio.mute_program", "audio.set_program_volume", "agents.connect", "history.collecting",
	favorites, "diagnostics.ignore",
}

func planReset(h *Host) (reset, error) {
	var plan reset
	var err error
	if plan.files, err = resetFiles(h); err != nil {
		return reset{}, err
	}
	plan.locks = lockFiles(h)
	for _, r := range rootFiles {
		if h.Exists(r.path) {
			plan.rooted = append(plan.rooted, r)
		}
	}
	for _, left := range h.Left() {
		name, _ := thing(left)
		// A wallpaper may only be there once its theme is back.
		if name == "appearance.wallpaper" {
			left.Why = nil
		}
		if !slices.Contains(passing, name) && !plan.covers(left) {
			plan.left = append(plan.left, left)
		}
	}
	// A theme brings a font, a wallpaper and more of its own, so it goes first.
	if i := slices.IndexFunc(plan.left, func(l Left) bool { return l.Row["name"] == "appearance.theme" }); i > 0 {
		theme := plan.left[i]
		plan.left = slices.Insert(slices.Delete(plan.left, i, i+1), 0, theme)
	}
	agents, _ := agentList(h)
	for _, agent := range agents {
		if agent["connected"] == true {
			plan.left = append(plan.left, Left{
				Row:  Row{"name": "agents.connect", "of": agent["name"], "was": "Off", "now": "On"},
				Back: *Back("agents.connect", Args{"id": agent["id"], "on": false}),
			})
		}
	}
	return plan, nil
}

// isLine is whether what this action changes is a line in a file that a reset clears, and so is gone with that.
func isLine(action string) bool {
	return slices.ContainsFunc([]string{"keys.", "environment.", "workspaces."}, func(of string) bool { return strings.HasPrefix(action, of) })
}

// covers is whether it goes with a file. What the firmware of a graphics card keeps is in none.
func (r reset) covers(left Left) bool {
	name, _ := thing(left)
	if name == "apps.set_startup" {
		return true
	}
	return !strings.HasSuffix(left.Back.With.Text("id"), " "+reservedMemory) &&
		slices.ContainsFunc(r.rooted, func(f rootFile) bool { return slices.Contains(f.holds, name) })
}

// thing is the setting or the action, and which of several things that changed.
func thing(left Left) (name, of string) {
	return left.Row.Text("name"), left.Row.Text("of")
}

func (r reset) rows() []Row {
	rows := []Row{}
	for _, left := range r.left {
		name, of := thing(left)
		row := Row{"id": strings.TrimSpace(name + " " + of)}
		for _, column := range []string{"name", "of", "of_called", "what", "was", "now", "was_called", "now_called"} {
			if v, ok := left.Row[column]; ok {
				row[column] = v
			}
		}
		if left.Why != nil {
			row["why_not"] = Why(left.Why)
		}
		rows = append(rows, row)
	}
	for _, f := range r.files {
		rows = append(rows, Row{"id": f.path, "file": f.path, "does": f.does})
	}
	for _, path := range r.locks {
		rows = append(rows, Row{"id": path, "file": path, "does": "remove"})
	}
	for _, f := range r.rooted {
		rows = append(rows, Row{"id": f.path, "file": f.path, "does": "remove", "password": true})
	}
	return rows
}
