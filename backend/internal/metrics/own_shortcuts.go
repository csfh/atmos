package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	texts := []Column{TextColumn("keys"), TextColumn("name"), TextColumn("command")}
	Offer(Action{Name: "keys.add_shortcut", Queue: "shortcuts", Takes: texts,
		Changes: func(_ *Host, a Args) (Effect, error) {
			keys, _, err := chordOf(a)
			return Effect{Of: a.Text("name"), Undo: Back("keys.remove_shortcut", Args{"keys": keys})}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", setShortcut(h, "", a) }})
	Offer(Action{Name: "keys.change_shortcut", Queue: "shortcuts", Takes: append([]Column{TextColumn("was")}, texts...),
		Changes: func(h *Host, a Args) (Effect, error) {
			had, err := ownShortcut(h, a.Text("was"))
			if err != nil {
				return Effect{}, err
			}
			keys, _, err := chordOf(a)
			return Effect{Of: a.Text("name"), Undo: Back("keys.change_shortcut", had.With("was", keys))}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", setShortcut(h, a.Text("was"), a) }})
	Offer(Action{Name: "keys.remove_shortcut", Queue: "shortcuts", Takes: []Column{TextColumn("keys")},
		Changes: func(h *Host, a Args) (Effect, error) {
			had, err := ownShortcut(h, a.Text("keys"))
			return Effect{Of: had.Text("name"), Undo: Back("keys.add_shortcut", had)}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", removeShortcut(h, a.Text("keys")) }})
}

var errNotOwn = errors.New("this shortcut wasn't added in Atmos")

// setShortcut has Hyprland run a command for keys that do nothing yet, in place of those that did it before.
func setShortcut(h *Host, was string, a Args) error {
	name, command := strings.TrimSpace(a.Text("name")), strings.TrimSpace(a.Text("command"))
	shown, bound, err := chordOf(a)
	if err := cmp.Or(err, About("name", oneLine(name)), About("command", oneLine(command))); err != nil {
		return err
	}
	if was != "" {
		if _, err := ownShortcut(h, was); err != nil {
			return err
		}
	}
	if shown != was {
		if err := free(h, shown); err != nil {
			return err
		}
	}
	code := fmt.Sprintf("hl.bind(%s, hl.dsp.exec_cmd(%s), { description = %s })", luaText(bound), luaText(command), luaText(name))
	err = configure(h, "shortcut."+shown, code, func(h *Host) bool {
		rows, err := shortcuts(h)
		return err == nil && slices.ContainsFunc(rows, func(r Row) bool { return r["keys"] == shown && r["does"] == name })
	})
	if err != nil || was == "" || was == shown {
		return err
	}
	// Last, so that there is always one that works.
	return removeShortcut(h, was)
}

// free says what keys do already, if they do something.
func free(h *Host, keys string) error {
	rows, err := shortcuts(h)
	if err != nil {
		return err
	}
	// Those of a mode such as resizing have its name in theirs, and are no hindrance.
	if at := slices.IndexFunc(rows, func(r Row) bool { return r["id"] == keys }); at >= 0 {
		return About("keys", fmt.Errorf("the keys %s are in use already: %s", keys, rows[at]["does"]))
	}
	return nil
}

func removeShortcut(h *Host, keys string) error {
	had, err := ownShortcut(h, keys)
	if err != nil {
		return err
	}
	return configure(h, "shortcut."+keys, "", func(h *Host) bool {
		rows, err := shortcuts(h)
		return err == nil && !slices.ContainsFunc(rows, func(r Row) bool { return r["keys"] == keys && r["does"] == had["name"] })
	})
}

var bindLine = regexp.MustCompile(`^hl\.bind\(".*", hl\.dsp\.exec_cmd\((".*")\), \{ description = (".*") \}\)$`)

// ownShortcut is what was given for a shortcut that was added here.
func ownShortcut(h *Host, keys string) (Args, error) {
	found := bindLine.FindStringSubmatch(hyprLine(h, "shortcut."+keys))
	if found == nil {
		return nil, errNotOwn
	}
	command, err := strconv.Unquote(found[1])
	name, also := strconv.Unquote(found[2])
	return Args{"keys": keys, "name": name, "command": command}, errors.Join(err, also)
}

var (
	heldKeys = []string{"Super", "Ctrl", "Alt", "Shift"}
	// What people call keys besides what is printed on them.
	otherNames = map[string]string{
		"win": "Super", "windows": "Super", "meta": "Super", "cmd": "Super", "control": "Ctrl", "option": "Alt",
		"return": "Enter", "escape": "Esc", "del": "Delete", "ins": "Insert",
	}
)

// chordOf has the keys that an action was given.
func chordOf(a Args) (shown, bound string, err error) {
	shown, bound, err = chord(a.Text("keys"))
	return shown, bound, About("keys", err)
}

// chord reads keys as somebody types them, such as "super shift r". It returns them as they are in the list of
// shortcuts, and as Hyprland takes them.
func chord(typed string) (shown, bound string, err error) {
	held := map[string]bool{}
	var last, sent string
	for _, part := range strings.FieldsFunc(typed, func(r rune) bool { return r == '+' || r == ' ' }) {
		name := cmp.Or(otherNames[strings.ToLower(part)], part)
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
	if last == "" {
		return "", "", errors.New("the keys need one besides Super, Ctrl, Alt, and Shift")
	}
	if !held["Super"] {
		if !held["Ctrl"] || !held["Alt"] {
			// Apps have the others for themselves, such as Ctrl + C.
			return "", "", errors.New("the keys must include Super, or both Ctrl and Alt")
		}
		if len(last) > 1 && last[0] == 'F' {
			return "", "", errors.New("the keys Ctrl + Alt with a function key switch to a text console")
		}
	}
	var names, codes []string
	for _, key := range heldKeys {
		if held[key] {
			names, codes = append(names, key), append(codes, strings.ToUpper(key))
		}
	}
	return strings.Join(append(names, last), " + "), strings.Join(append(codes, sent), " + "), nil
}

// itsOwnName matches the keys that are called the same everywhere: letters, and the function keys.
var itsOwnName = regexp.MustCompile(`^([A-Za-z]|[Ff]([1-9]|1[0-2]))$`)

// pressed is the name of a key in the list of shortcuts, and Hyprland's.
func pressed(name string) (shown, sent string) {
	upper := strings.ToUpper(name)
	if itsOwnName.MatchString(name) {
		return upper, upper
	}
	// Digits by their place, as Omarchy does: with Shift they send something else.
	for code := 10; code <= 19; code++ {
		if keycode(code) == name {
			return name, "code:" + strconv.Itoa(code)
		}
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
