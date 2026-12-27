package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// composeFile holds what the Compose key types, besides what it does everywhere.
const composeFile = ".XCompose"

// composeStart is what a new one begins with, as it is read in place of X's.
const composeStart = "include \"%L\"\n\n"

func init() {
	Register(Table{
		Name: "input.compose", On: Files(5*time.Second, composeFile), Key: "keys",
		Columns: []Column{TextColumn("keys"), TextColumn("text"), FlagColumn("own")},
		Read:    composed,
	})
	keys, text := TextColumn("keys"), TextColumn("text")
	Offer(Action{Name: "input.add_compose", Queue: "compose", Takes: []Column{keys, text},
		Changes: func(_ *Host, a Args) (Effect, error) {
			now, err := composeKeys(a.Text("keys"))
			return Effect{Of: now, Undo: Back("input.remove_compose", Args{"keys": now})}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", compose(h, "", a.Text("keys"), a.Text("text")) }})
	Offer(Action{Name: "input.change_compose", Queue: "compose", Takes: []Column{TextColumn("was"), keys, text},
		Changes: func(h *Host, a Args) (Effect, error) {
			was, had, err := ownSequence(h, a.Text("was"))
			if err != nil {
				return Effect{}, err
			}
			now, err := composeKeys(a.Text("keys"))
			return Effect{Of: now, Undo: Back("input.change_compose", Args{"was": now, "keys": was, "text": had})}, err
		},
		Run: func(h *Host, a Args) (string, error) {
			return "", compose(h, a.Text("was"), a.Text("keys"), a.Text("text"))
		}})
	Offer(Action{Name: "input.remove_compose", Queue: "compose", Takes: []Column{keys},
		Changes: func(h *Host, a Args) (Effect, error) {
			was, had, err := ownSequence(h, a.Text("keys"))
			return Effect{Of: was, Undo: Back("input.add_compose", Args{"keys": was, "text": had})}, err
		},
		Run: func(h *Host, a Args) (string, error) { return "", compose(h, a.Text("keys"), "", "") }})
}

// composeKeys are keys that somebody typed, as they are in the list.
func composeKeys(typed string) (string, error) {
	syms, err := composeSyms(typed)
	return composeShown(syms), About("keys", err)
}

// ownSequence has the keys of one that the user added, as they are in the list, and what they type.
func ownSequence(h *Host, typed string) (keys, text string, err error) {
	syms, err := composeSyms(typed)
	if err != nil {
		return "", "", err
	}
	all, err := compositions(h, h.Home(composeFile), "", true, 0)
	if err != nil {
		return "", "", err
	}
	i := slices.IndexFunc(all, func(c composition) bool { return c.own && slices.Equal(c.syms, syms) })
	if i < 0 {
		return "", "", notOwnSequence(syms)
	}
	return composeShown(syms), all[i].text, nil
}

func notOwnSequence(syms []string) error {
	return fmt.Errorf("there is no sequence of yours with the keys %s", composeShown(syms))
}

var (
	// A sequence, up to and with its text. What follows is a name for it, or a comment.
	composeLine = regexp.MustCompile(`^\s*<Multi_key>((?:\s*<\w+>)+)\s*:\s*"((?:[^"\\]|\\.)*)"`)
	composeKey  = regexp.MustCompile(`<(\w+)>`)
	composeAlso = regexp.MustCompile(`^\s*include\s+"([^"]+)"`)

	composeText   = strings.NewReplacer(`\\`, `\`, `\"`, `"`)
	composeQuoted = strings.NewReplacer(`\`, `\\`, `"`, `\"`)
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

type composition struct {
	syms []string
	text string
	own  bool
}

func (c composition) row() Row {
	return Row{"keys": composeShown(c.syms), "text": c.text, "own": c.own}
}

// overlaps is whether only one of two can work: X keeps the later, and drops the other.
func (c composition) overlaps(syms []string) bool {
	n := min(len(c.syms), len(syms))
	return slices.Equal(c.syms[:n], syms[:n])
}

func readCompose(line string) (composition, bool) {
	found := composeLine.FindStringSubmatch(line)
	if found == nil || found[2] == "" {
		return composition{}, false
	}
	c := composition{text: composeText.Replace(found[2])}
	for _, key := range composeKey.FindAllStringSubmatch(found[1], -1) {
		c.syms = append(c.syms, key[1])
	}
	return c, true
}

// xCompose is the file with the thousands of accents and symbols that come with X, for the language in use.
func xCompose(h *Host) string {
	const locales = "/usr/share/X11/locale/"
	set := map[string]string{}
	for _, variable := range h.Environment() {
		name, value, _ := strings.Cut(variable, "=")
		set[name] = value
	}
	// The first of them holds.
	locale := cmp.Or(set["LC_ALL"], set["LC_CTYPE"], set["LANG"])
	if own := locales + locale + "/Compose"; locale != "" && !strings.Contains(locale, "/") && h.Exists(own) {
		return own
	}
	// That of most languages.
	return locales + "en_US.UTF-8/Compose"
}

// compositions are those of the file and of what it includes, such as Omarchy's emoji. X's are in the file x, and
// left out without that.
func compositions(h *Host, file, x string, own bool, depth int) ([]composition, error) {
	text, err := h.Text(file)
	if err != nil {
		return nil, err
	}
	if text == "" && own {
		text = composeStart
	}
	var all []composition
	for line := range strings.Lines(text) {
		var more []composition
		if also := composeAlso.FindStringSubmatch(line); also != nil && depth < 4 {
			name := strings.ReplaceAll(also[1], "%H", h.Home(""))
			if x != "" {
				name = strings.ReplaceAll(name, "%L", x)
			}
			if strings.HasPrefix(name, "/") && !strings.Contains(name, "%") {
				if more, err = compositions(h, name, x, false, depth+1); err != nil {
					return nil, err
				}
			}
		} else if c, ok := readCompose(line); ok {
			// One with keys that can't be typed in a dialog is only shown.
			syms, err := composeSyms(composeShown(c.syms))
			c.own = own && err == nil && slices.Equal(syms, c.syms)
			more = []composition{c}
		}
		for _, c := range more {
			all = slices.DeleteFunc(all, func(old composition) bool { return old.overlaps(c.syms) })
			all = append(all, c)
		}
	}
	return all, nil
}

// composed lists them with the own ones first.
func composed(h *Host) ([]Row, error) {
	all, err := compositions(h, h.Home(composeFile), "", true, 0)
	var own, others []Row
	for _, c := range all {
		if c.own {
			own = append(own, c.row())
		} else {
			others = append(others, c.row())
		}
	}
	return append(own, others...), err
}

// compose has keys type a text, in place of what was. Without keys, what was only goes. One of X's only gives way to
// what was there before.
func compose(h *Host, was, keys, text string) error {
	file := h.Home(composeFile)
	x := xCompose(h)
	if h.Restoring() {
		x = ""
	}
	all, err := compositions(h, file, x, true, 0)
	if err != nil {
		return err
	}
	var old []string
	if was != "" {
		if old, err = composeSyms(was); err != nil {
			return err
		}
		if !slices.ContainsFunc(all, func(c composition) bool { return c.own && slices.Equal(c.syms, old) }) {
			return notOwnSequence(old)
		}
	}
	line := ""
	if keys != "" || was == "" {
		syms, err := composeSyms(keys)
		if err != nil {
			return About("keys", err)
		}
		text = strings.TrimSpace(text)
		if err := cmp.Or(About("text", checkComposed(text)), About("keys", composeFree(all, syms, old))); err != nil {
			return err
		}
		line = "<Multi_key> <" + strings.Join(syms, "> <") + `> : "` + composeQuoted.Replace(text) + `"`
	}
	err = h.Edit(file, func(had string) (string, error) { return withCompose(had, old, line), nil })
	if err != nil {
		return err
	}
	if err := h.Run("omarchy-restart-xcompose"); err != nil {
		return fmt.Errorf("saved, but it works only after you sign in again: %w", err)
	}
	return nil
}

// checkComposed is what is wrong with a text to type.
func checkComposed(text string) error {
	switch {
	case text == "":
		return errors.New("the text can't be empty")
	case strings.ContainsAny(text, "\n\r\x00"):
		return errors.New("the text can only be one line")
	case len(text) > 255:
		return errors.New("the text is too long")
	}
	return nil
}

// composeFree is what else these keys, or the first of them, already type, but for the old ones.
func composeFree(all []composition, syms, old []string) error {
	for _, c := range all {
		switch {
		case slices.Equal(c.syms, old) || !c.overlaps(syms):
		case len(c.syms) == len(syms):
			return fmt.Errorf("the keys %s already type %s", composeShown(syms), c.text)
		default:
			return fmt.Errorf("the keys overlap with %s, which type %s", composeShown(c.syms), c.text)
		}
	}
	return nil
}

// withCompose is the file with a line in place of that of the old keys, or at its end without those. An empty line
// only takes the old one out.
func withCompose(had string, old []string, line string) string {
	if had == "" {
		had = composeStart
	}
	if old == nil {
		if !strings.HasSuffix(had, "\n") {
			had += "\n"
		}
		return had + line + "\n"
	}
	var out strings.Builder
	for l := range strings.Lines(had) {
		if c, ok := readCompose(l); ok && slices.Equal(c.syms, old) {
			if line == "" {
				continue
			}
			l = line + l[len(composeLine.FindString(l)):] // with what was said behind it
		}
		out.WriteString(l)
	}
	return out.String()
}
