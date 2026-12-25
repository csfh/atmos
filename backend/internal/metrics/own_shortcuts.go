package metrics

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "keys.add_shortcut", Queue: "shortcuts", Takes: []Column{TextColumn("keys"), TextColumn("name"), TextColumn("command")},
		Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: addShortcut})
	Offer(Action{Name: "keys.remove_shortcut", Queue: "shortcuts", Takes: []Column{TextColumn("keys")},
		Logs: func(h *Host, a Args) string {
			rows, _ := shortcuts(h)
			return called(rows, "keys", a.Text("keys"))
		},
		Run: func(h *Host, a Args) (string, error) {
			keys := a.Text("keys")
			if hyprLine(h, "shortcut."+keys) == "" {
				return "", errors.New("this shortcut wasn't added in Atmos")
			}
			return "", configure(h, "shortcut."+keys, "", func(h *Host) bool {
				rows, err := shortcuts(h)
				return err == nil && !slices.ContainsFunc(rows, func(r Row) bool { return r["keys"] == keys && r["added"] == true })
			})
		}})
}

// addShortcut has Hyprland run a command for keys that do nothing yet.
func addShortcut(h *Host, a Args) (string, error) {
	name, command := strings.TrimSpace(a.Text("name")), strings.TrimSpace(a.Text("command"))
	shown, bound, err := chord(a.Text("keys"))
	switch {
	case err != nil:
		return "", err
	case name == "" || command == "":
		return "", errors.New("a shortcut needs a name and a command")
	case strings.ContainsAny(name+command, "\n\r\x00"):
		return "", errOneLine
	}
	rows, err := shortcuts(h)
	if err != nil {
		return "", err
	}
	for _, r := range rows {
		// Those of a mode such as resizing have its name in theirs, and are no hindrance.
		if r["id"] == shown {
			return "", fmt.Errorf("the keys %s are in use already: %s", shown, r["does"])
		}
	}
	code := fmt.Sprintf("hl.bind(%s, hl.dsp.exec_cmd(%s), { %s })", luaText(bound), luaText(command), described(name))
	return "", configure(h, "shortcut."+shown, code, func(h *Host) bool {
		rows, err := shortcuts(h)
		return err == nil && slices.ContainsFunc(rows, func(r Row) bool { return r["keys"] == shown && r["does"] == name })
	})
}

func described(name string) string { return "description = " + luaText(name) }

// isAdded is whether a shortcut is one that was added here, and not another for the same keys.
func isAdded(h *Host, keys, does string) bool {
	return strings.HasSuffix(hyprLine(h, "shortcut."+keys), "{ "+described(does)+" })")
}

var (
	heldKeys = []string{"Super", "Ctrl", "Alt", "Shift"}
	// What people call keys besides what is printed on them.
	otherNames = map[string]string{
		"win": "Super", "windows": "Super", "meta": "Super", "cmd": "Super", "control": "Ctrl", "option": "Alt",
		"return": "Enter", "escape": "Esc", "del": "Delete", "ins": "Insert",
	}
)

// chord reads keys as somebody types them, such as "super shift r". It returns them as they are in the list of
// shortcuts, and as Hyprland takes them.
func chord(typed string) (shown, bound string, err error) {
	held := map[string]bool{}
	var last, sent string
	for _, part := range strings.FieldsFunc(typed, func(r rune) bool { return r == '+' || r == ' ' }) {
		name := part
		if other := otherNames[strings.ToLower(part)]; other != "" {
			name = other
		}
		if at := slices.IndexFunc(heldKeys, func(key string) bool { return strings.EqualFold(key, name) }); at >= 0 {
			held[heldKeys[at]] = true
			continue
		}
		if last != "" {
			return "", "", errors.New("the keys can only have one besides Super, Ctrl, Alt, and Shift")
		}
		if last, sent = pressed(name); last == "" {
			return "", "", fmt.Errorf("the keys can't include %q, which isn't a key that Atmos knows", part)
		}
	}
	function := len(last) > 1 && last[0] == 'F'
	switch {
	case last == "":
		return "", "", errors.New("the keys need one besides Super, Ctrl, Alt, and Shift")
	case !held["Super"] && !(held["Ctrl"] && held["Alt"]):
		// Apps have the others for themselves, such as Ctrl + C.
		return "", "", errors.New("the keys must include Super, or both Ctrl and Alt")
	case !held["Super"] && function:
		return "", "", errors.New("the keys Ctrl + Alt with a function key switch to a text console")
	}
	var names, codes []string
	for _, key := range heldKeys {
		if held[key] {
			names, codes = append(names, key), append(codes, strings.ToUpper(key))
		}
	}
	return strings.Join(append(names, last), " + "), strings.Join(append(codes, sent), " + "), nil
}

// pressed is the name of a key in the list of shortcuts, and Hyprland's.
func pressed(name string) (shown, sent string) {
	upper := strings.ToUpper(name)
	if len(name) == 1 && upper[0] >= 'A' && upper[0] <= 'Z' {
		return upper, upper
	}
	if len(name) == 1 && name[0] >= '0' && name[0] <= '9' {
		// By their place, as Omarchy does: with Shift they send something else.
		for code := 10; code <= 19; code++ {
			if keycode(code) == name {
				return name, "code:" + strconv.Itoa(code)
			}
		}
	}
	if n, err := strconv.Atoi(strings.TrimPrefix(upper, "F")); err == nil && upper == "F"+strconv.Itoa(n) && n >= 1 && n <= 12 {
		return upper, upper
	}
	for _, key := range []string{"Home", "End", "Insert"} {
		if strings.EqualFold(key, name) {
			return key, upper
		}
	}
	for code, key := range keyNames {
		if strings.EqualFold(key, name) && !strings.HasPrefix(code, "mouse") {
			return key, strings.ToUpper(code)
		}
	}
	return "", ""
}
