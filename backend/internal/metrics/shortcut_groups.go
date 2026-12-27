package metrics

import (
	"cmp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// shortcutFiles are those with Omarchy's own shortcuts, and what each is about. What two of them have is about the
// first, and those of other files are about nothing in particular.
var shortcutFiles = []struct{ name, group string }{
	{"clipboard", "clipboard"}, {"input-method", "language"}, {"tiling", "windows"}, {"utilities", "tools"},
	{"dictation", "dictation"}, {"applications", "apps"}, {"media", "media"}, {"jis", "language"},
}

// shortcutGroups says what a shortcut is about, by what it does. Hyprland doesn't know, but the files say it word for
// word, or with a number after it.
func shortcutGroups(h *Host) func(does string) string {
	groups := map[string]string{}
	for _, file := range shortcutFiles {
		// Without it, its shortcuts are only not told apart.
		text, _ := h.Text(omarchyShare + "default/hypr/bindings/" + file.name + ".lua")
		for part := range strings.SplitSeq(text, `"`) {
			if _, had := groups[part]; !had {
				groups[part] = file.group
			}
		}
	}
	return func(does string) string {
		return closerGroup(cmp.Or(groups[does], groups[strings.TrimRight(does, "0123456789")]), does)
	}
}

// closerGroups tell apart the many shortcuts of the two largest files, by the first of these words in what they do.
var closerGroups = map[string][]struct {
	group string
	words []string
}{
	"windows": {
		{"window_groups", []string{"group"}},
		{"displays", []string{"monitor"}},
		{"workspaces", []string{"workspace", "scratchpad", "quake console"}},
		{"window_sizes", []string{"expand window", "shrink window", "resize window", "window width", "full width"}},
	},
	"tools": {
		{"displays", []string{"laptop display"}},
		{"notifications", []string{"notification", "reminder"}},
		{"capture", []string{"capture", "screenshot", "screenrecording", "webcam", "color picker"}},
	},
}

func closerGroup(group, does string) string {
	does = strings.ToLower(does)
	for _, closer := range closerGroups[group] {
		if slices.ContainsFunc(closer.words, func(word string) bool { return strings.Contains(does, word) }) {
			return closer.group
		}
	}
	return group
}
