package entering

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// Ask is a dialog as a client has it, with what is typed in its fields by name. Into is the argument that a typed
// number goes in, "value" for a setting; where it is empty what is typed is text. Scale is the slider that is typed for.
type Ask struct {
	Dialog view.Dialog       `json:"dialog"`
	Does   view.Call         `json:"does"`
	Into   string            `json:"into,omitempty"`
	Scale  *view.Scale       `json:"scale,omitempty"`
	Typed  map[string]string `json:"typed"`
}

// Result is what to draw of what is typed: a note by field, what atmosd will make of a field where it isn't what was typed,
// what the button says, and the call to run once it can be accepted.
type Result struct {
	Fields  map[string]Note   `json:"fields,omitempty"`
	Written map[string]string `json:"written,omitempty"`
	// Hidden are the fields whose value is not shown while it is typed, as the name beside them is a secret.
	Hidden map[string]bool `json:"hidden,omitempty"`
	Button string          `json:"button"`
	// Value is the number that is typed for a slider.
	Value *float64 `json:"value,omitempty"`
	// Same is that all is as it was before, so that there is nothing to do.
	Same bool       `json:"same,omitempty"`
	Call *view.Call `json:"call,omitempty"`
}

// Note is what to say beside a field. An error is something that is wrong with what is typed, and a note is only news.
// Lacks is an error that a field is empty, which is only worth saying once accepting was tried.
type Note struct {
	Text  string `json:"text"`
	Error bool   `json:"error,omitempty"`
	Lacks bool   `json:"lacks,omitempty"`
}

// Check is what to say of a dialog as it is typed in, against what atmosd knows of the machine. The call is nil while
// something is missing or wrong.
func Check(m machine.Machine, ask Ask) Result {
	out := Result{Fields: map[string]Note{}, Written: map[string]string{}, Hidden: hidden(ask), Button: ask.Dialog.Button}
	for _, f := range ask.Dialog.Fields {
		if lacks(f, ask.Typed) {
			out.Fields[f.Name] = Note{Text: wanted(ask, f), Error: true, Lacks: true}
		}
	}
	replaced := replacing(m, ask)
	if replaced != "" {
		out.Fields["name"] = Note{Text: replaced}
		out.Button = "Replace"
	}
	if taken := takenKeys(m, ask); taken != "" {
		out.Fields["keys"] = Note{Text: taken}
	}
	if written := writtenKeys(ask); written != "" {
		out.Written["keys"] = written
	}
	if isSlider(ask) {
		out = checkValue(out, ask)
	}
	if !anyError(out) {
		call := final(ask, replaced != "", out.Value)
		out.Call, out.Same = &call, same(ask, out.Written)
	}
	return out
}
