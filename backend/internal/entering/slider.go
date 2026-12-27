package entering

// checkValue is what is typed for the slider of a dialog, as the value that it will be. A value that can't be is an
// error of its field.
func checkValue(out Result, ask Ask) Result {
	f := ask.Dialog.Fields[0]
	if lacks(f, ask.Typed) {
		return out
	}
	v, err := Typed(*ask.Scale, ask.Typed[f.Name])
	if err != nil {
		out.Fields[f.Name] = Note{Text: err.Error(), Error: true}
		return out
	}
	out.Written[f.Name], out.Value = ask.Scale.Write.Write(v), &v
	return out
}
