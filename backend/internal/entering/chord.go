package entering

import (
	"slices"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

// Chord is the keys that a search asks for, by the names they have here.
type Chord []string

// held are the keys that are held down, and arrows the keys that are the arrows.
var (
	held   = []string{"super", "ctrl", "alt", "shift"}
	arrows = []string{"left", "right", "up", "down"}
)

// ChordOf is the keys of more than one, some of them held: "super shift s", "Win+Return" or "ctrl-alt-del". "Control" alone
// may as well be a word.
func ChordOf(query string) (Chord, bool) {
	chord := parseKeys(query)
	return chord, len(chord) > 1 && slices.ContainsFunc(chord, func(key string) bool { return slices.Contains(held, key) })
}

// SingleKey is the one key of a query, for what is found by no word: "escape".
func SingleKey(query string) (Chord, bool) {
	chord := parseKeys(query)
	return chord, len(chord) == 1
}

// parseKeys reads the keys of a query in their names here, each once.
func parseKeys(query string) Chord {
	var keys Chord
	for _, part := range strings.FieldsFunc(strings.ToLower(query), func(r rune) bool { return unicode.IsSpace(r) || r == '+' }) {
		// The minus is a key too, where it stands alone.
		pieces := []string{part}
		if part != "-" {
			pieces = strings.Split(part, "-")
		}
		for _, piece := range pieces {
			if piece == "" {
				continue
			}
			if key := called(piece); !slices.Contains(keys, key) {
				keys = append(keys, key)
			}
		}
	}
	return keys
}

// Rank is how well a shortcut like "Super + Shift + S" fits the keys: 0 for just these keys, 1 for these and more, 2 for keys
// that only begin like these. ok is false when it doesn't fit at all.
func (c Chord) Rank(shortcut string) (rank int, ok bool) {
	var keys []string
	for part := range strings.SplitSeq(strings.ToLower(shortcut), " + ") {
		keys = append(keys, strings.Fields(part)...)
	}
	switch {
	case c.all(keys, isKey):
		if len(keys) != len(c) {
			return 1, true
		}
		return 0, true
	case c.all(keys, beginsKey):
		return 2, true
	}
	return 0, false
}

// all is whether each of the asked keys is one of the keys of a shortcut, as is said by is.
func (c Chord) all(keys []string, is func(asked, key string) bool) bool {
	for _, asked := range c {
		if !slices.ContainsFunc(keys, func(key string) bool { return is(asked, key) }) {
			return false
		}
	}
	return true
}

// isKey is whether an asked key is the key of a shortcut, where an arrow is any of the four.
func isKey(asked, key string) bool {
	return asked == key || asked == "arrow" && slices.Contains(arrows, key)
}

// beginsKey is whether a name that is typed begins the key of a shortcut, such as "cop" for "copy". One letter is not enough.
func beginsKey(asked, key string) bool {
	return asked == key || utf8.RuneCountInString(asked) > 1 && strings.HasPrefix(key, asked)
}

// IsSure is whether these can only be keys, and no words: then a combination that nothing has is free.
func (c Chord) IsSure() bool {
	for _, key := range c {
		if slices.Contains(held, key) || utf8.RuneCountInString(key) == 1 || isFunctionKey(key) {
			continue
		}
		return false
	}
	return true
}

// isFunctionKey is F1 to F255, which is what Hyprland takes.
func isFunctionKey(key string) bool {
	n, ok := strings.CutPrefix(key, "f")
	_, err := strconv.ParseUint(n, 10, 8)
	return ok && err == nil
}

// aliases are the names of keys that have another one here, or a sign that is the key.
var aliases = map[string]string{
	"win":         "super",
	"windows":     "super",
	"meta":        "super",
	"cmd":         "super",
	"command":     "super",
	"mod":         "super",
	"logo":        "super",
	"control":     "ctrl",
	"strg":        "ctrl",
	"option":      "alt",
	"opt":         "alt",
	"return":      "enter",
	"escape":      "esc",
	"del":         "delete",
	"spacebar":    "space",
	"prtsc":       "print",
	"prtscn":      "print",
	"printscreen": "print",
	"arrows":      "arrow",
	"click":       "button",
	"wheel":       "scroll",
	"comma":       ",",
	"period":      ".",
	"dot":         ".",
	"slash":       "/",
	"minus":       "-",
	"plus":        "=",
	"equals":      "=",
	"equal":       "=",
	"backtick":    "`",
	"grave":       "`",
}

// called is the name that a key has here, where another one has a different name elsewhere, or a sign.
func called(key string) string {
	if name, ok := aliases[key]; ok {
		return name
	}
	return key
}
