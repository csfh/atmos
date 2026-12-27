package entering

import (
	"maps"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
)

// final is the call that does what the dialog is for, with what is typed in it. A slider's value goes where that says,
// and a setting gets what is typed as its value. Fields that are left empty are left out, but a password keeps its
// spaces.
func final(ask Ask, replaced bool, value *float64) view.Call {
	call := ask.Does
	if isSlider(ask) && value != nil {
		return moved(call, *ask.Slide, *value)
	}
	given := givenFields(ask)
	if call.Op == "metrics.set" {
		call.Value = ""
		if len(given) > 0 {
			call.Value = given[len(given)-1].text
		}
		return call
	}
	args := view.Args{}
	maps.Copy(args, argsOf(call))
	for _, g := range given {
		args[g.name] = g.text
	}
	// Saving never replaces a profile by itself, and here that was said.
	if call.Name == "profiles.save" && replaced {
		call.Name = "profiles.update"
	}
	call.Value = args
	return call
}

// moved is the call with where to move a slider, as moving it by hand would ask for.
func moved(call view.Call, slide view.Slide, to float64) view.Call {
	var value any = to
	if slide.AsText {
		value = strconv.FormatFloat(to, 'f', -1, 64)
	}
	if call.Op == "metrics.set" {
		call.Value = value
		return call
	}
	args := view.Args{}
	maps.Copy(args, argsOf(call))
	args[slide.Into] = value
	call.Value = args
	return call
}

// given is what was typed in a field that is not left empty.
type given struct{ name, text string }

// givenFields are the fields that have something typed in them, in the order of the dialog.
func givenFields(ask Ask) []given {
	var out []given
	for _, f := range ask.Dialog.Fields {
		text := ask.Typed[f.Name]
		if f.Name != "password" {
			text = strings.TrimSpace(text)
		}
		if text != "" {
			out = append(out, given{f.Name, text})
		}
	}
	return out
}
