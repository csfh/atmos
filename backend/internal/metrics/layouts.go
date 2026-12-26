package metrics

import (
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy has a file for each workspace with a layout of its own, which Hyprland runs as it loads.
const layoutsFolder = omarchyState + "workspace-layouts/"

var (
	layouts     = []string{"dwindle", "scrolling", "floating"}
	savedLayout = regexp.MustCompile(`mode = "([a-z]+)"`)
	numberOnly  = regexp.MustCompile(`^[1-9]\d{0,2}$`)
)

func init() {
	Register(Table{
		Name: "workspaces.layouts", On: Files(polled, layoutsFolder), Key: "workspace",
		Columns: []Column{TextColumn("workspace"), TextColumn("layout")},
		Read:    workspaceLayouts,
	})
	Offer(Action{
		Name: "workspaces.set_layout", Queue: "workspaces.layouts", Takes: []Column{TextColumn("workspace"), TextColumn("layout")},
		Run: func(h *Host, a Args) (string, error) { return "", setLayout(h, a.Text("workspace"), a.Text("layout")) },
		Changes: func(h *Host, a Args) (Effect, error) {
			rows, err := workspaceLayouts(h)
			was, own := rowOf(rows, "workspace", a.Text("workspace"))["layout"].(string)
			if !own {
				was = "default"
			}
			return Effect{
				Of: "Workspace " + a.Text("workspace"), Was: titled(was), Now: titled(a.Text("layout")),
				Undo: Back("workspaces.set_layout", a.With("layout", was)),
			}, err
		},
	})
}

// workspaceLayouts are the workspaces that don't follow the default.
func workspaceLayouts(h *Host) ([]Row, error) {
	files, err := h.List(h.Home(layoutsFolder))
	if err != nil {
		return nil, err
	}
	rows := []Row{}
	for _, file := range files {
		workspace, ok := strings.CutSuffix(file, ".lua")
		if !ok || !numberOnly.MatchString(workspace) {
			continue
		}
		text, err := h.Text(h.Home(layoutsFolder + file))
		if err != nil {
			return nil, err
		}
		if found := savedLayout.FindStringSubmatch(text); found != nil {
			rows = append(rows, Row{"workspace": workspace, "layout": found[1]})
		}
	}
	return rows, nil
}

// setLayout does for any workspace what Omarchy's own command does only for the one that is open. With
// "default" it has none of its own any more, and as only a reload forgets it, there is one either way.
func setLayout(h *Host, workspace, layout string) error {
	if !numberOnly.MatchString(workspace) {
		return errors.New("only a workspace with a number can have a layout of its own")
	}
	text := ""
	if layout != "default" {
		if !slices.Contains(layouts, layout) {
			return fmt.Errorf("there is no layout called %s", layout)
		}
		text = fmt.Sprintf("o.workspace_mode({ workspace = %s, mode = %s })\n", luaText(workspace), luaText(layout))
	}
	if err := h.Edit(h.Home(layoutsFolder+workspace+".lua"), func(string) (string, error) { return text, nil }); err != nil {
		return err
	}
	if err := h.Run("omarchy-restart-hyprctl"); err != nil {
		return err
	}
	// The bar shows the layout, and the dock makes room by it. Without them there is nothing to tell.
	for _, part := range []string{"omarchy.workspaces", "omarchy.dock"} {
		_ = h.Run("omarchy-shell", "-q", part, "refresh")
	}
	return nil
}
