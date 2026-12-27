package metrics

import (
	"cmp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// composeFile holds what the Compose key types, besides what it does everywhere.
const composeFile = ".XCompose"

// composeStart is what a new one begins with, as it is read in place of X's.
const composeStart = "include \"%L\"\n\n"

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
