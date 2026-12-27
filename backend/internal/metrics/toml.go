package metrics

import (
	"slices"
	"strings"
)

// tomlValue finds a key in a section of the simple TOML that Omarchy's shell reads.
func tomlValue(text, section, key string) (string, bool) {
	inside := false
	for l := range strings.Lines(text) {
		l = strings.TrimSpace(l)
		if strings.HasPrefix(l, "[") {
			inside = strings.HasPrefix(l, "["+section+"]")
			continue
		}
		name, value, ok := strings.Cut(l, "=")
		if inside && ok && strings.TrimSpace(name) == key {
			value, _, _ = strings.Cut(value, " #")
			return strings.Trim(strings.TrimSpace(value), `"`), true
		}
	}
	return "", false
}

// withTomlValue sets a key in a section, and adds either when it isn't there. What somebody noted beside the
// value stays.
func withTomlValue(text, section, key, value string) string {
	entry := key + " = " + value
	lines := strings.Split(strings.TrimRight(text, "\n"), "\n")
	inside, after := false, -1
	for i, l := range lines {
		l = strings.TrimSpace(l)
		if strings.HasPrefix(l, "[") {
			inside = strings.HasPrefix(l, "["+section+"]")
		}
		if !inside || l == "" {
			continue
		}
		if name, had, ok := strings.Cut(lines[i], "="); ok && strings.TrimSpace(name) == key {
			had, note, noted := strings.Cut(had, " #")
			space := had[:len(had)-len(strings.TrimLeft(had, " \t"))]
			lines[i] = name + "=" + space + value
			if noted {
				lines[i] += had[len(strings.TrimRight(had, " \t")):] + " #" + note
			}
			return strings.Join(lines, "\n") + "\n"
		}
		after = i + 1
	}
	if after < 0 {
		if text != "" {
			lines = append(lines, "")
		} else {
			lines = nil
		}
		return strings.Join(append(lines, "["+section+"]", entry), "\n") + "\n"
	}
	return strings.Join(slices.Insert(lines, after, entry), "\n") + "\n"
}
