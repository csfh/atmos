package metrics

import (
	"cmp"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "keys.shortcuts", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("keys"), TextColumn("does"), TextColumn("also"), TextColumn("command").Optional(), TextColumn("group").Optional()},
		Read:    shortcuts,
	})
}

// shortcutFiles are those with Omarchy's own shortcuts, and what each is about. What two of them have is about the
// first, and those of other files are about nothing in particular.
var shortcutFiles = []struct{ name, group string }{
	{"clipboard", "clipboard"}, {"input-method", "language"}, {"tiling", "windows"}, {"utilities", "tools"},
	{"dictation", "dictation"}, {"applications", "apps"}, {"media", "media"}, {"jis", "language"},
}

// shortcutGroups says what a shortcut is about, by what it does. Hyprland doesn't know, but the files say it word for
// word, or with a number after it.
func shortcutGroups(h *Host) func(does string) string {
	groups := map[string]string{}
	for _, file := range shortcutFiles {
		// Without it, its shortcuts are only not told apart.
		text, _ := h.Text(omarchyShare + "default/hypr/bindings/" + file.name + ".lua")
		for part := range strings.SplitSeq(text, `"`) {
			if _, had := groups[part]; !had {
				groups[part] = file.group
			}
		}
	}
	return func(does string) string {
		return closerGroup(cmp.Or(groups[does], groups[strings.TrimRight(does, "0123456789")]), does)
	}
}

// closerGroups tell apart the many shortcuts of the two largest files, by the first of these words in what they do.
var closerGroups = map[string][]struct {
	group string
	words []string
}{
	"windows": {
		{"window_groups", []string{"group"}},
		{"displays", []string{"monitor"}},
		{"workspaces", []string{"workspace", "scratchpad", "quake console"}},
		{"window_sizes", []string{"expand window", "shrink window", "resize window", "window width", "full width"}},
	},
	"tools": {
		{"displays", []string{"laptop display"}},
		{"notifications", []string{"notification", "reminder"}},
		{"capture", []string{"capture", "screenshot", "screenrecording", "webcam", "color picker"}},
	},
}

func closerGroup(group, does string) string {
	does = strings.ToLower(does)
	for _, closer := range closerGroups[group] {
		if slices.ContainsFunc(closer.words, func(word string) bool { return strings.Contains(does, word) }) {
			return closer.group
		}
	}
	return group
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

// keys is what to press for it: "Super + Shift + R".
func (b binding) keys() string {
	var keys []string
	for _, held := range []struct {
		bit  int
		name string
	}{{64, "Super"}, {4, "Ctrl"}, {8, "Alt"}, {1, "Shift"}} {
		if b.Modmask&held.bit != 0 {
			keys = append(keys, held.name)
		}
	}
	key := b.Key
	if key == "" && b.Keycode > 0 {
		key = keycode(b.Keycode)
	}
	if name := keyNames[strings.ToLower(key)]; name != "" {
		key = name
	} else if len(key) > 1 && strings.ToUpper(key) == key || len(key) == 1 {
		key = strings.ToUpper(key[:1]) + strings.ToLower(key[1:])
	}
	return strings.Join(append(keys, strings.TrimPrefix(key, "XF86")), " + ")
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
		row := Row{"id": id, "keys": keys, "does": does, "also": ""}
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
		var others []string
		for j, other := range same {
			if j != i {
				others = append(others, other["does"].(string))
			}
		}
		row["also"] = strings.Join(others, ", ")
	}
}

var keyNames = map[string]string{
	"return": "Enter", "space": "Space", "escape": "Esc", "backspace": "Backspace", "print": "Print", "comma": ",", "period": ".", "slash": "/",
	"minus": "-", "equal": "=", "semicolon": ";", "apostrophe": "'", "grave": "`", "bracketleft": "[", "bracketright": "]",
	"mouse:272": "Left button", "mouse:273": "Right button", "mouse:274": "Middle button", "mouse_down": "Scroll down", "mouse_up": "Scroll up",
	"left": "Left", "right": "Right", "up": "Up", "down": "Down", "tab": "Tab", "delete": "Delete",
}

// keycode names the keys that Omarchy binds by position.
func keycode(code int) string {
	switch {
	case code >= 10 && code <= 18:
		return strconv.Itoa(code - 9)
	case code == 19:
		return "0"
	case code == 20:
		return "-"
	case code == 21:
		return "="
	case code == 34:
		return "["
	case code == 35:
		return "]"
	case code == 49:
		return "`"
	case code == 59:
		return ","
	case code == 60:
		return "."
	case code == 61:
		return "/"
	case code == 201: // F23, which is what the key of this name sends
		return "Copilot"
	}
	return "key " + strconv.Itoa(code)
}
