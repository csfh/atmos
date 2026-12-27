package metrics

import (
	"cmp"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "keys.shortcuts", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("keys"), TextColumn("does"), ListColumn("also"), TextColumn("command").Optional(), TextColumn("group").Optional()},
		Read:    shortcuts,
	})
}

// luaDispatcher is how Hyprland writes what a shortcut of a Lua configuration does. Its argument
// is only a number of Hyprland's own.
var luaDispatcher = regexp.MustCompile(`^HL\.Dispatcher\((.+)\)$`)

// dispatched says what a shortcut without a description does, from Hyprland's name for it.
func dispatched(name, arg string) string {
	if f := luaDispatcher.FindStringSubmatch(name); f != nil {
		name, arg = f[1], ""
	}
	switch name {
	case "", "__lua":
		return ""
	case "exec", "execr", "exec_cmd", "exec_raw":
		if arg == "" {
			return "Runs a command"
		}
		return "Runs " + arg
	case "killactive", "window.close":
		return "Close the window"
	case "forcekillactive", "window.kill":
		return "Force the window to close"
	case "togglefloating", "window.float":
		return "Float the window, or tile it"
	case "fullscreen", "window.fullscreen":
		return "Fill the screen with the window"
	}
	words := strings.NewReplacer(".", " ", "_", " ").Replace(name)
	return strings.TrimSpace(strings.ToUpper(words[:1]) + words[1:] + " " + arg)
}

// binding is one of Hyprland's.
type binding struct {
	Modmask     int
	Key         string
	Keycode     int
	Submap      string
	Release     bool
	LongPress   bool
	Description string
	Dispatcher  string
	Arg         string
}

func shortcuts(h *Host) ([]Row, error) {
	var all []binding
	if err := h.Hyprland("binds", &all); err != nil {
		return nil, err
	}
	// Hyprland does everything that is bound to the same keys, unless one waits for them to be held
	// or let go.
	type press struct {
		keys, submap    string
		release, longer bool
	}
	together := map[press][]Row{}
	var rows []Row
	seen := map[string]int{}
	group := shortcutGroups(h)
	for _, b := range all {
		does := cmp.Or(b.Description, dispatched(b.Dispatcher, b.Arg))
		// The lid of a laptop is bound like a key, but is none.
		if does == "" || strings.HasPrefix(b.Key, "switch:") {
			continue
		}
		keys := b.keys()
		id := strings.TrimSpace(keys + " " + b.Submap)
		if seen[id]++; seen[id] > 1 {
			id += " " + strconv.Itoa(seen[id])
		}
		row := Row{"id": id, "keys": keys, "does": does, "also": []string{}}
		if own, err := ownShortcut(h, keys); err == nil && own["name"] == does {
			row["command"] = own["command"]
		} else if about := group(does); about != "" {
			row["group"] = about
		}
		rows = append(rows, row)
		of := press{keys, b.Submap, b.Release, b.LongPress}
		together[of] = append(together[of], row)
	}
	for _, same := range together {
		tellOthers(same)
	}
	return rows, nil
}

// tellOthers says in each of these what the others do.
func tellOthers(same []Row) {
	for i, row := range same {
		others := []string{}
		for j, other := range same {
			if j != i {
				others = append(others, other.Text("does"))
			}
		}
		row["also"] = others
	}
}
