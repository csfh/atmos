package pages

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// button is one that runs an action.
type button struct {
	action string
	args   view.Args
	// on is what of args tells it apart from the same action elsewhere on its page.
	on []string
	// label is what its row is called, and says what is on the button itself.
	label, hint, says string
	// question is asked first. It is empty when it just happens.
	question string
	fields   []view.Field
	file     *view.File
	count    *count
	menu     *menu
	// meanwhile is what to do while it runs.
	meanwhile []view.Stage
}

// count is the table of what a button is for, and what to say of that many rows.
type count struct {
	table string
	says  func(rows int) string
}

// menu is what has to be chosen first, which is there in place of the button: the argument that it is for, what there
// is, and what to call it.
type menu struct {
	argument string
	values   []string
	called   func(string) string
}

// run is a button for an action, in a row of its own.
func run(action, label, hint, says string) Item {
	return Item{kind: view.Press, label: label, hint: hint, run: &button{action: action, label: label, hint: hint, says: says}}
}

// given is an argument that the action always gets.
func (i Item) given(name string, value any) Item {
	i.run.args = view.Args{name: value}
	if text, ok := value.(string); ok {
		i.run.on = append(i.run.on, text)
	} else {
		i.run.on = append(i.run.on, map[bool]string{true: "true", false: "false"}[value == true])
	}
	return i
}

// first is an argument for when it isn't done yet, but only looked at.
func (i Item) first(name string, value any) Item { i.run.args = view.Args{name: value}; return i }

// confirm asks this first.
func (i Item) confirm(question string) Item { i.run.question = question; return i }

// fields asks for these first.
func (i Item) fields(all ...field_) Item {
	for _, f := range all {
		i.run.fields = append(i.run.fields, view.Field(f))
	}
	return i
}

// opens asks for a file with one of these endings first.
func (i Item) opens(endings ...string) Item {
	i.run.file = &view.File{Kind: "open", Title: i.label, Endings: endings, Into: "file"}
	return i
}

// saves asks for where to write a file first, and suggests this name.
func (i Item) saves(name string) Item {
	i.run.file = &view.File{Kind: "save", Title: i.label, Name: name, Into: "file"}
	return i
}

// counts says beside the button how much there is for it to do.
func (i Item) counts(table string, says func(rows int) string) Item {
	i.run.count = &count{table, says}
	return i
}

// each has one of these values chosen first, for this argument.
func (i Item) each(argument string, called func(string) string, values ...string) Item {
	i.run.menu = &menu{argument, values, called}
	return i
}

// meanwhile says what to do while it runs, one after the other.
func (i Item) meanwhile(stages ...view.Stage) Item { i.run.meanwhile = stages; return i }

func (b *button) call() view.Call { return view.Run(b.action, b.args, b.on...) }

// anywhere are the titles of dialogs that say what they are about, from whatever page.
var anywhere = map[string]string{
	"power.restart":   "Restart the machine?",
	"power.shut_down": "Shut down the machine?",
}

// button is how a client shows it.
func (b *button) button() view.Button {
	call := b.call()
	out := view.Button{Label: b.says, Does: &call, File: b.file, Danger: b.question != "", Meanwhile: b.meanwhile}
	if b.question == "" && len(b.fields) == 0 {
		return out
	}
	title := b.label
	if b.question != "" {
		title += "?"
	}
	if whole, ok := anywhere[b.action]; ok {
		title = whole
	}
	body := b.question
	if body == "" {
		// What follows the first sentence is about its row.
		first, _, more := strings.Cut(b.hint, ". ")
		body = first
		if more {
			body += "."
		}
	}
	out.Asks = &view.Dialog{Title: title, Body: body, Fields: slices.Clone(b.fields), Button: b.says, Danger: out.Danger}
	return out
}

// offer is a button that is there while its reading says so.
type offer struct {
	button *button
	holds  func(metric.Metric, any) bool
}

func always(i Item) offer { return offer{i.run, nil} }

// whileOn and whileOff are for a toggle that is that.
func whileOn(i Item) offer {
	return offer{i.run, func(_ metric.Metric, v any) bool { return v == true }}
}
func whileOff(i Item) offer {
	return offer{i.run, func(_ metric.Metric, v any) bool { return v == false }}
}

// whileSome and whileNone are for when there is some of it, and when there is none or it is off.
func whileSome(i Item) offer {
	return offer{i.run, func(m metric.Metric, v any) bool { return m.Without == "" || v != m.Without }}
}

func whileNone(i Item) offer {
	return offer{i.run, func(m metric.Metric, v any) bool { return m.Without != "" && v == m.Without }}
}

// offered are the buttons that are there with this reading of its metric. Without a value there is no telling, so what
// might help is there. What the machine doesn't have can't be changed.
func (i Item) offered(m machine.Machine) []*button {
	of, _ := metric.Named(i.metric())
	now := m.Reading(i.metric())
	var out []*button
	for _, offer := range i.offers {
		value := now.Values[""]
		switch {
		case offer.holds == nil,
			value == nil && (now.State == metric.Failed || now.State == metric.Denied),
			value != nil && offer.holds(of, value):
			out = append(out, offer.button)
		}
	}
	return out
}

// Buttons are what can be done with the item now: its button, or those of its reading that the machine offers.
func (i Item) Buttons(m machine.Machine) []view.Button {
	if i.run != nil {
		return []view.Button{i.run.button()}
	}
	if len(i.offers) == 0 {
		return nil
	}
	var out []view.Button
	for _, b := range i.offered(m) {
		out = append(out, b.button())
	}
	return out
}
