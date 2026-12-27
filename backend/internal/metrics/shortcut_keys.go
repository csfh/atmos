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

// chordOf has the keys that an action was given.
func chordOf(a Args) (shown, bound string, err error) {
	shown, bound, err = chord(a.Text("keys"))
	return shown, bound, About("keys", err)
}

// ShortcutKeys are the keys of a shortcut that somebody typed, as they are in the list.
func ShortcutKeys(typed string) (string, error) {
	shown, _, err := chord(typed)
	return shown, About("keys", err)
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
