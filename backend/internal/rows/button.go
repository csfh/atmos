package rows

import "github.com/csfh/atmos/backend/internal/view"

// press is a button that just does it.
func press(label string, does view.Call) view.Button { return view.Button{Label: label, Does: &does} }

// confirmed is a button that takes something away, and asks this first. The title of the question is the label with
// the name of its row, which is the name of what follows, if anything does: "Remove the shortcut for Firefox?".
func confirmed(label, question string, does view.Call, of ...string) view.Button {
	b := press(label, does)
	b.Danger = true
	b.Asks = &view.Dialog{Body: question, Button: label, Danger: true}
	if len(of) > 0 {
		b.Asks.Of = of[0]
	}
	return b
}

// asked is a button that asks for these first. Tells is what it does with them.
func asked(label, tells string, does view.Call, fields ...view.Field) view.Button {
	b := press(label, does)
	for i, f := range fields {
		if f.Now == "" {
			fields[i].Now = does.Arg(f.Name)
		}
	}
	b.Asks = &view.Dialog{Body: tells, Button: label, Fields: fields}
	return b
}
