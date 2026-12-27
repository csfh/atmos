package entering

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/words"
)

// wordKeys are the keys that are written as words, and are a key of their own even when they aren't a letter or a function.
var wordKeys = []string{"enter", "space", "tab", "esc", "backspace", "delete", "insert", "home", "end", "print", "menu", "pageup", "pagedown"}

// words that are the names of modifier keys, which a query can be about rather than keys.
var modifierWords = []string{"command", "control", "logo", "meta", "mod", "option", "windows"}

// Combination is keys as they are written in the list of shortcuts: "win+shift f7" as "Super + Shift + F7". It is for held
// keys and one more, and nothing else. ok is false for any other query.
func Combination(query string) (string, bool) {
	chord, ok := ChordOf(query)
	if !ok {
		return "", false
	}
	var heldKeys, others []string
	for _, key := range chord {
		if slices.Contains(held, key) {
			heldKeys = append(heldKeys, key)
		} else {
			others = append(others, key)
		}
	}
	if len(others) != 1 {
		return "", false
	}
	key := others[0]
	if !chord.IsSure() && !slices.Contains(wordKeys, key) && !slices.Contains(arrows, key) {
		return "", false
	}
	parts := make([]string, 0, len(held)+1)
	for _, modifier := range held {
		if slices.Contains(heldKeys, modifier) {
			parts = append(parts, words.Raised(modifier))
		}
	}
	return strings.Join(append(parts, shownKey(key)), " + "), true
}

// shownKey is a key as the list writes it.
func shownKey(key string) string {
	switch key {
	case "pageup":
		return "Page Up"
	case "pagedown":
		return "Page Down"
	}
	return words.Raised(key)
}

// OnlyKeys is Combination, if the query can't be about anything else: "control s" may become "control sound", and "ctrl s"
// or "control+s" won't.
func OnlyKeys(query string) (string, bool) {
	isWord := func(part string) bool { return slices.Contains(modifierWords, strings.ToLower(part)) }
	combined, ok := Combination(query)
	if !ok {
		return "", false
	}
	if strings.Contains(query, "+") || !slices.ContainsFunc(strings.Fields(query), isWord) {
		return combined, true
	}
	return "", false
}
