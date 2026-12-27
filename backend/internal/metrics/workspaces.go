package metrics

import (
	"cmp"
	"fmt"
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "workspaces.open", On: Every(polled), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("display"), NumberColumn("windows", Count), TextColumn("apps")},
		Read:    workspaces,
	})
	Register(Table{
		Name: "workspaces.rules", On: Every(polled), Key: "workspace",
		Columns: []Column{TextColumn("workspace"), TextColumn("display"), FlagColumn("persistent"), FlagColumn("removable")},
		Read:    workspaceRules,
	})
	Offer(Action{
		Name:  "workspaces.assign",
		Queue: "workspaces.rules",
		Takes: []Column{TextColumn("workspace"), TextColumn("display"), FlagColumn("persistent")},
		Run:   assignWorkspace,
		Changes: func(h *Host, a Args) (Effect, error) {
			does, err := workspaceRule(h, a.Text("workspace"))
			does.Now = ruleWords(h, a.Text("display"), a.Flag("persistent"))
			return does, err
		},
	})
	Offer(Action{
		Name: "workspaces.release", Queue: "workspaces.rules", Takes: []Column{TextColumn("workspace")},
		Changes: func(h *Host, a Args) (Effect, error) { return workspaceRule(h, a.Text("workspace")) },
		Run: func(h *Host, a Args) (string, error) {
			setting := "workspace." + a.Text("workspace")
			if hyprLine(h, setting) == "" {
				return "", Absent("Atmos has no rule for that workspace")
			}
			return "", configure(h, setting, "", func(*Host) bool { return true })
		},
	})
	Register(Toggle{
		Name: "workspaces.swipe", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) { return hyprLine(h, "workspaces.swipe") != "", nil },
		Write: func(h *Host, on bool) error {
			code := ""
			if on {
				code = `hl.gesture({ fingers = 3, direction = "horizontal", action = "workspace" })`
			}
			return configure(h, "workspaces.swipe", code, func(*Host) bool { return true })
		},
	})
	Register(hyprToggle("workspaces.back_and_forth", "binds.workspace_back_and_forth"))
	Register(hyprToggle("workspaces.move_pointer", "cursor.warp_on_change_workspace"))
}

func workspaces(h *Host) ([]Row, error) {
	type open struct {
		ID            int
		Name, Monitor string
		Windows       float64
	}
	var all []open
	if err := h.Hyprland("workspaces", &all); err != nil {
		return nil, err
	}
	slices.SortFunc(all, func(a, b open) int { return a.ID - b.ID }) // the special ones are below 0
	apps := appsOn(h)
	var rows []Row
	for _, w := range all {
		rows = append(rows, Row{"name": w.Name, "display": w.Monitor, "windows": w.Windows, "apps": strings.Join(apps[w.Name], ", ")})
	}
	return rows, nil
}

// appsOn names the apps that have a window on each workspace, each once. Without an answer there are none:
// how many windows there are is still known.
func appsOn(h *Host) map[string][]string {
	var all []struct {
		Class, InitialClass, Title string
		Mapped                     bool
		Workspace                  struct{ Name string }
	}
	if h.Hyprland("clients", &all) != nil || len(all) == 0 {
		return nil
	}
	looks := programLooks(h)
	on := map[string][]string{}
	for _, w := range all {
		class := cmp.Or(w.Class, w.InitialClass)
		name := cmp.Or(looks(class, class[strings.LastIndexByte(class, '.')+1:]).name, class)
		// A web app without an entry of its own: chrome-example.com__inbox-Default.
		if m := webApp.FindStringSubmatch(class); m != nil && name == class {
			name = m[1]
		}
		// A game is known by its title. That of another window may say what somebody reads or writes.
		if title := strings.TrimSpace(w.Title); gameWindow.MatchString(class) && name == class && title != "" {
			name = title
		}
		if at := w.Workspace.Name; w.Mapped && name != "" && !slices.Contains(on[at], name) {
			on[at] = append(on[at], name)
		}
	}
	for _, names := range on {
		slices.SortFunc(names, func(a, b string) int { return strings.Compare(strings.ToLower(a), strings.ToLower(b)) })
	}
	return on
}

var gameWindow = regexp.MustCompile(`^(gamescope|steam_app_\d+)$`)

var webApp = regexp.MustCompile(`^[a-z]+-([^_/]+\.[^_/]+)__.*-[^-]+$`)

func workspaceRules(h *Host) ([]Row, error) {
	var all []struct {
		WorkspaceString, Monitor string
		Persistent               bool
	}
	if err := h.Hyprland("workspacerules", &all); err != nil {
		return nil, err
	}
	byName := map[string]Row{} // a later rule adds to an earlier one
	for _, r := range all {
		row := byName[r.WorkspaceString]
		if row == nil {
			row = Row{
				"workspace": r.WorkspaceString, "display": "", "persistent": false,
				"removable": hyprLine(h, "workspace."+r.WorkspaceString) != "",
			}
			byName[r.WorkspaceString] = row
		}
		if r.Monitor != "" {
			row["display"] = r.Monitor
		}
		row["persistent"] = row["persistent"] == true || r.Persistent
	}
	var rows []Row
	for _, row := range byName {
		rows = append(rows, row)
	}
	sortRows(rows, "workspace")
	return rows, nil
}

// workspaceRule is what a workspace was assigned to in Atmos before a change of that, and what has it so again.
func workspaceRule(h *Host, workspace string) (Effect, error) {
	does := Effect{Of: "Workspace " + workspace, Undo: Back("workspaces.release", Args{"workspace": workspace})}
	rows, err := workspaceRules(h)
	if rule := rowOf(rows, "workspace", workspace); rule["removable"] == true {
		display, _ := rule["display"].(string)
		does.Was = ruleWords(h, display, rule["persistent"] == true)
		does.Undo = Back("workspaces.assign", Args{"workspace": workspace, "display": display, "persistent": rule["persistent"]})
	}
	return does, err
}

func ruleWords(h *Host, display string, persistent bool) string {
	if persistent {
		return displayName(h, display) + ", kept when empty"
	}
	return displayName(h, display)
}

var plainWorkspace = regexp.MustCompile(`^([1-9]\d{0,2}|name:[\w -]{1,32})$`)

func assignWorkspace(h *Host, a Args) (string, error) {
	workspace, display := a.Text("workspace"), a.Text("display")
	if !plainWorkspace.MatchString(workspace) {
		return "", fmt.Errorf("a workspace is a number, or name: and its name, not %q", workspace)
	}
	displays, err := monitors(h)
	if err != nil {
		return "", err
	}
	known := false
	for _, m := range displays {
		known = known || m.Name == display
	}
	if !known {
		return "", notConnected(display)
	}
	code := fmt.Sprintf("hl.workspace_rule({ workspace = %s, monitor = %s, persistent = %v })",
		luaText(workspace), luaText(display), a.Flag("persistent"))
	return "", configure(h, "workspace."+workspace, code, func(h *Host) bool {
		rows, err := workspaceRules(h)
		for _, r := range rows {
			if r["workspace"] == workspace && r["display"] == display {
				return err == nil
			}
		}
		return false
	})
}
