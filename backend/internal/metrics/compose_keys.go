package metrics

import (
	"errors"
	"fmt"
	"slices"
	"strings"
)

// namedKeys are those that are written as words.
var namedKeys = []string{"Space", "Up", "Down", "Left", "Right", "Tab"}

// keysyms are what X calls the keys that aren't letters or digits.
var keysyms = map[string]string{
	"Space": "space", "Up": "Up", "Down": "Down", "Left": "Left", "Right": "Right", "Tab": "Tab",
	"!": "exclam", `"`: "quotedbl", "#": "numbersign", "$": "dollar", "%": "percent", "&": "ampersand", "'": "apostrophe",
	"(": "parenleft", ")": "parenright", "*": "asterisk", "+": "plus", ",": "comma", "-": "minus", ".": "period", "/": "slash",
	":": "colon", ";": "semicolon", "<": "less", "=": "equal", ">": "greater", "?": "question", "@": "at",
	"[": "bracketleft", `\`: "backslash", "]": "bracketright", "^": "asciicircum", "_": "underscore", "`": "grave",
	"{": "braceleft", "|": "bar", "}": "braceright", "~": "asciitilde",
}

// composeSyms reads keys as somebody types them, such as "space n" or "omw". It returns X's names of them.
func composeSyms(typed string) ([]string, error) {
	var syms []string
	for part := range strings.FieldsSeq(typed) {
		if i := slices.IndexFunc(namedKeys, func(name string) bool { return strings.EqualFold(name, part) }); i >= 0 {
			syms = append(syms, keysyms[namedKeys[i]])
			continue
		}
		for _, c := range part {
			switch sym := keysyms[string(c)]; {
			case sym != "":
				syms = append(syms, sym)
			case c >= 'a' && c <= 'z', c >= 'A' && c <= 'Z', c >= '0' && c <= '9':
				syms = append(syms, string(c))
			case c >= 0xa1 && c <= 0xff:
				syms = append(syms, fmt.Sprintf("U%04X", c))
			default:
				return nil, fmt.Errorf("the keys can't include %q", string(c))
			}
		}
	}
	switch {
	// One alone would take the place of all that begin with it, such as every accent on an n.
	case len(syms) < 2:
		return nil, errors.New("the keys must be at least two")
	case len(syms) > 9:
		return nil, errors.New("the keys can't be more than nine")
	}
	return syms, nil
}

// composeShown is how keys are written in the list.
func composeShown(syms []string) string {
	names := make([]string, len(syms))
	for i, sym := range syms {
		names[i] = sym
		for name, of := range keysyms {
			if of == sym {
				names[i] = name
			}
		}
		var c rune
		if n, _ := fmt.Sscanf(sym, "U%04X", &c); n == 1 && len(sym) == 5 {
			names[i] = string(c)
		}
	}
	return strings.Join(names, " ")
}
