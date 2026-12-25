package metrics

import "testing"

func TestShortcutsAreGroupedByWhatTheyActOn(t *testing.T) {
	for does, want := range map[string]string{
		"Close window":                    "windows",
		"Swap window to the left":         "windows",
		"Shrink window left a little":     "window_sizes",
		"Move window to group on left":    "window_groups",
		"Move grouped window focus right": "window_groups",
		"Move window to workspace 3":      "workspaces",
		"Move window to scratchpad":       "workspaces",
		"Move workspace to left monitor":  "displays",
		"Monitor scaling up":              "displays",
	} {
		if got := closerGroup("windows", does); got != want {
			t.Errorf("%s: %s, not %s", does, got, want)
		}
	}
	for does, want := range map[string]string{
		"Theme menu": "tools", "Clear reminders": "notifications", "Toggle laptop display mirroring": "displays",
		"Extract text (OCR) from screenshot": "capture", "Make webcam overlay larger": "capture",
	} {
		if got := closerGroup("tools", does); got != want {
			t.Errorf("%s: %s, not %s", does, got, want)
		}
	}
	// Those of other files stay as they are.
	if got := closerGroup("apps", "Terminal on a new workspace"); got != "apps" {
		t.Error(got)
	}
}
