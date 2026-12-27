package metrics

import (
	"cmp"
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
	Register(Toggle{
		Name: "workspaces.swipe", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) { return hyprLine(h, "workspaces.swipe") != "", nil },
		Write: func(h *Host, on bool) error {
			code := ""
			if on {
				code = `hl.gesture({ fingers = 3, direction = "horizontal", action = "workspace" })`
			}
			return configure(h, "workspaces.swipe", code, nil)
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
