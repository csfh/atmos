package metrics

import (
	"slices"
	"strings"
)

// linesOf are the lines of a file, of which an empty one has none.
func linesOf(text string) []string {
	if text = strings.TrimRight(text, "\n"); text == "" {
		return nil
	}
	return strings.Split(text, "\n")
}

// fileOf is the text of a file with these lines.
func fileOf(lines []string) string {
	if len(lines) == 0 {
		return ""
	}
	return strings.Join(lines, "\n") + "\n"
}

// withLine has a line in place of those that it replaces, or at the end if there are none. "" only takes them away.
func withLine(lines []string, replaces func(string) bool, line string) []string {
	at := slices.IndexFunc(lines, replaces)
	lines = slices.DeleteFunc(slices.Clone(lines), replaces)
	switch {
	case line == "":
		return lines
	case at < 0:
		return append(lines, line)
	}
	return slices.Insert(lines, at, line)
}
