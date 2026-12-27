package entering

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/metrics"
)

// writtenKeys is what atmosd will make of keys typed for a shortcut or a Compose sequence, in the usual spelling, where
// that isn't what was typed: "win+shift f7" becomes "Super + Shift + F7". "" when it is what was typed, or the keys are
// none that atmosd would write.
func writtenKeys(ask Ask) string {
	if !hasField(ask, "keys") {
		return ""
	}
	typed := ask.Typed["keys"]
	var written string
	var err error
	switch ask.Does.Name {
	case "input.add_compose", "input.change_compose":
		written, err = metrics.ComposeKeys(typed)
	case "keys.add_shortcut", "keys.change_shortcut":
		written, err = metrics.ShortcutKeys(typed)
	}
	if err != nil {
		return "" // more may be to come, and atmosd says what is wrong with them
	}
	if written == strings.TrimSpace(typed) {
		return ""
	}
	return written
}
