package metrics

import (
	"path"
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// entry is a .desktop file.
type entry map[string]string

func (e entry) yes(key string) bool { return strings.EqualFold(e[key], "true") }

// starts is whether the program of an entry is there. Some entries stay when a program is removed, and
// nothing happens when they are opened. One that can't be told is taken to be there.
func (e entry) starts(h *Host) bool {
	first, _, _ := strings.Cut(e["Exec"], " ")
	for _, program := range []string{e["TryExec"], first} {
		if !plainProgram.MatchString(program) {
			continue
		}
		if strings.Contains(program, "/") {
			if path.IsAbs(program) && !h.Exists(program) {
				return false
			}
		} else if !h.Has(program) {
			return false
		}
	}
	return true
}

func readEntry(h *Host, file string) (entry, error) {
	text, err := h.File(file)
	if err != nil {
		return nil, err
	}
	e := entry{}
	inside := false
	for l := range strings.Lines(string(text)) {
		l = strings.TrimSpace(l)
		if strings.HasPrefix(l, "[") {
			inside = l == "[Desktop Entry]"
			continue
		}
		if key, value, ok := strings.Cut(l, "="); inside && ok && !strings.HasPrefix(l, "#") {
			if key = strings.TrimSpace(key); e[key] == "" {
				e[key] = strings.TrimSpace(value)
			}
		}
	}
	return e, nil
}

// plainProgram is a name or a path without quotes, variables or anything else to work out.
var plainProgram = regexp.MustCompile(`^/?[\w.+-][\w./+-]*$`)

const (
	entryHead   = "[Desktop Entry]\n"
	madeByAtmos = "X-Atmos=true"
)

// These find what readEntry does, which goes by neither the space around it nor the ends of the lines.
var (
	headLine   = regexp.MustCompile(`(?m)^[^\S\n]*\[Desktop Entry\][^\S\n]*\n`)
	hiddenLine = regexp.MustCompile(`(?m)^[^\S\n]*Hidden[^\S\n]*=.*\n?`)
)

// headed puts a line at the start of an entry.
func headed(text, line string) string {
	at := headLine.FindStringIndex(text)
	if at == nil {
		return text
	}
	return text[:at[1]] + line + "\n" + text[at[1]:]
}

func withoutHidden(text string) string { return hiddenLine.ReplaceAllString(text, "") }

var plainWord = regexp.MustCompile(`^[\w.-]+$`)

// shellWord is a text as a shell takes it for one word.
func shellWord(text string) string {
	if plainWord.MatchString(text) {
		return text
	}
	return "'" + strings.ReplaceAll(text, "'", `'\''`) + "'"
}
