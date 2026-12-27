package entering

import (
	"fmt"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// takenKeys is what the keys typed do already, if they do something, unless they are the keys that the call changes.
func takenKeys(m machine.Machine, ask Ask) string {
	if !hasField(ask, "keys") {
		return ""
	}
	typed := ask.Typed["keys"]
	switch ask.Does.Name {
	case "input.add_compose", "input.change_compose":
		return takenSequence(m, ask.Does, typed)
	case "keys.add_shortcut", "keys.change_shortcut":
		return takenShortcut(m, ask.Does, typed)
	}
	return ""
}

// takenSequence is what a Compose sequence typed does already. One key alone begins many, and more are to come, so it
// says nothing. Where one sequence begins another, only one of them can work.
func takenSequence(m machine.Machine, call view.Call, typed string) string {
	keys := Sequence(typed)
	if len(keys) < 2 {
		return ""
	}
	for _, r := range m.Rows("input.compose") {
		there := r.Text("keys")
		if argText(call, "was") == there || !begins(there, keys) {
			continue
		}
		text := strings.TrimRight(r.Text("text"), ".")
		if there == strings.Join(keys, " ") {
			return fmt.Sprintf("The keys %s already type %s.", there, text)
		}
		return fmt.Sprintf("The keys overlap with %s, which type %s.", there, text)
	}
	return ""
}

// begins is whether the keys of a sequence on the list go as far as the keys typed, one for one.
func begins(there string, keys []string) bool {
	theirs := strings.Split(there, " ")
	for i := range min(len(theirs), len(keys)) {
		if theirs[i] != keys[i] {
			return false
		}
	}
	return true
}

// takenShortcut is what keys typed for a shortcut do already, if they do something.
func takenShortcut(m machine.Machine, call view.Call, typed string) string {
	keys, ok := Combination(typed)
	if !ok || argText(call, "was") == keys {
		return ""
	}
	for _, r := range m.Rows("keys.shortcuts") {
		if r.Text("id") == keys {
			return fmt.Sprintf("%s is in use already: %s.", keys, strings.TrimRight(r.Text("does"), "."))
		}
	}
	return ""
}
