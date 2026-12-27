package entering

import "github.com/csfh/atmos/backend/internal/words"

// checkValue is what is typed for the slider of a dialog, as the value that it will be. A value that can't be is an
// error of its field, and still what arrow keys go on from.
func checkValue(out Result, ask Ask) Result {
	f, scale := ask.Dialog.Fields[0], ask.Slide.Scale
	if lacks(f, ask.Typed) {
		return out
	}
	v, err := Typed(scale, ask.Typed[f.Name])
	if err != nil {
		out.Fields[f.Name] = Note{Text: words.Sentence(err.Error()), Error: true}
		if typed, ok := Read(scale, ask.Typed[f.Name]); ok {
			out.Value = &typed
		}
		return out
	}
	out.Written[f.Name], out.Value = scale.Write.Write(v), &v
	return out
}
