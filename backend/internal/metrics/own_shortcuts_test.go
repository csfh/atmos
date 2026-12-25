package metrics

import (
	"strings"
	"testing"
)

func TestKeysAreReadAsTheyAreTyped(t *testing.T) {
	for typed, want := range map[string][2]string{
		"super shift r":        {"Super + Shift + R", "SUPER + SHIFT + R"},
		"Shift+Win+Return":     {"Super + Shift + Enter", "SUPER + SHIFT + RETURN"},
		"control + ALT + ,":    {"Ctrl + Alt + ,", "CTRL + ALT + COMMA"},
		"Super + 0":            {"Super + 0", "SUPER + code:19"},
		"super f12":            {"Super + F12", "SUPER + F12"},
		"super super home":     {"Super + Home", "SUPER + HOME"},
		"Super + Ctrl + Esc":   {"Super + Ctrl + Esc", "SUPER + CTRL + ESCAPE"},
		"Super + Alt + Delete": {"Super + Alt + Delete", "SUPER + ALT + DELETE"},
	} {
		if shown, bound, err := chord(typed); err != nil || shown != want[0] || bound != want[1] {
			t.Errorf("%q: %q, %q, %v", typed, shown, bound, err)
		}
	}
	for typed, why := range map[string]string{
		"": "need one", "super": "need one", "super a b": "only have one", "ctrl c": "must include", "f5": "must include", "r": "must include",
		"ctrl alt f3": "text console", "super banana": "banana", "super f13": "f13", "super é": "é", "super mouse_down": "mouse_down", `super "`: "isn't a key",
	} {
		// The window shows what begins like this at the field for the keys.
		if _, _, err := chord(typed); err == nil || !strings.Contains(err.Error(), why) || !strings.HasPrefix(err.Error(), "the keys ") {
			t.Errorf("%q: %v", typed, err)
		}
	}
}
