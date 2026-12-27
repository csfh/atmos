package entering

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// lacks is whether a field that is needed is left empty.
func lacks(f view.Field, typed map[string]string) bool {
	return !f.Optional && strings.TrimSpace(typed[f.Name]) == ""
}

// wanted is what a field that is empty asks for: "Enter a name". A field with no label of its own is the value of a
// slider, or else the thing that the title says is changed.
func wanted(ask Ask, f view.Field) string {
	if f.Label != "" {
		return words.Missing(f.Label)
	}
	if changed, ok := strings.CutPrefix(ask.Dialog.Title, "Change "); ok && !isSlider(ask) {
		return words.Missing(words.Capital(changed))
	}
	return words.Missing("Value")
}

// same is whether every field says what it did before, maybe written another way, as without its unit. One that was empty
// or only had a suggestion is for something new.
func same(ask Ask, written map[string]string) bool {
	for _, f := range ask.Dialog.Fields {
		now := strings.TrimSpace(f.Now)
		if now == "" || f.Suggested || strings.TrimSpace(ask.Typed[f.Name]) != now && written[f.Name] != now {
			return false
		}
	}
	return len(ask.Dialog.Fields) > 0
}

// hasField is whether the dialog asks for a field of this name.
func hasField(ask Ask, name string) bool {
	for _, f := range ask.Dialog.Fields {
		if f.Name == name {
			return true
		}
	}
	return false
}

// anyError is whether a field has something wrong with what is typed in it.
func anyError(out Result) bool {
	for _, note := range out.Fields {
		if note.Error {
			return true
		}
	}
	return false
}

// isSlider is whether what is typed is a number for a slider, and not text.
func isSlider(ask Ask) bool { return ask.Slide != nil && len(ask.Dialog.Fields) > 0 }
