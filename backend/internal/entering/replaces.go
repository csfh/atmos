package entering

import (
	"strings"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

// replacing is what a name that is typed for a dialog that adds something would replace, if it is there already: "" when
// nothing is.
func replacing(m machine.Machine, ask Ask) string {
	if !hasField(ask, "name") {
		return ""
	}
	name := strings.TrimSpace(ask.Typed["name"])
	switch ask.Does.Name {
	case "environment.set":
		return replacedVariable(m, name)
	case "profiles.save":
		for _, r := range m.Rows("profiles.saved") {
			if r.Text("name") == name {
				return "This replaces the profile with the same name."
			}
		}
	}
	return ""
}

// replacedVariable says what the variable of this name holds now, which a new value would replace. A value that is a
// password is not told, and a path is told by its start.
func replacedVariable(m machine.Machine, name string) string {
	for _, r := range m.Rows("environment.variables") {
		if r.Text("name") != name {
			continue
		}
		return variableReplaced(r)
	}
	return ""
}

// variableReplaced is what is said of a variable that is there already.
func variableReplaced(r metric.Row) string {
	now := r.Text("value")
	switch {
	case r.Flag("secret"):
		return "This replaces the current value, which may be a password or key."
	case now == "":
		return "This variable already exists, and is empty."
	case utf8.RuneCountInString(now) > 120:
		// A path can be thousands of letters long. Its start is enough to know it by.
		return "This replaces the current value, “" + string([]rune(now)[:100]) + "…”."
	}
	return "This replaces the current value, “" + now + "”."
}
