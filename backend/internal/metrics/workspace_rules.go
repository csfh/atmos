package metrics

import (
	"fmt"
	"regexp"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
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
			return "", configure(h, setting, "", nil)
		},
	})
}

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
		display := rule.Text("display")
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
	if _, err := connected(h, display); err != nil {
		return "", err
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
