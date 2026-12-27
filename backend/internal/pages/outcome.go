package pages

import (
	"fmt"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Outcome is what atmosd says of a change, and what of it couldn't be done, with the names that settings have on the
// pages.
func Outcome(done metric.Done) view.Outcome {
	if len(done.Would) > 0 {
		return view.Outcome{Says: fileWouldChange(done.Would)}
	}
	var said []string
	if done.Said != "" {
		said = append(said, done.Said)
	}
	for _, missed := range done.Missed {
		said = append(said, "Couldn't change "+which(missed.Names)+": "+missed.Reason+".")
	}
	return view.Outcome{Says: strings.Join(said, " "), Short: len(done.Missed) > 0}
}

// Turned is what to say of a change that was undone or made again. Its page may be far from the open one.
func Turned(m machine.Machine, done metric.Done, undone bool) view.Outcome {
	out := Outcome(done)
	if done.Change == nil {
		return out
	}
	told := Tell(m, done.Change)
	out.Page, out.Of = told.Page, told.Name()
	if out.Short { // not all that a profile changed may be possible any more
		return out
	}
	out.Says = told.Turned(undone)
	return out
}

// few is how many settings are named one by one.
const few = 6

// which are a few settings by their names, or how many there are on which pages.
func which(settings []string) string {
	type on struct {
		page  string
		names []string
	}
	var all []*on
	for _, setting := range settings {
		name := Name{Name: fmt.Sprintf("%q", setting)} // it may be anything that somebody has written in a file
		if _, ok := metric.Named(setting); ok {
			name = NameOf(setting)
		}
		at := slices.IndexFunc(all, func(o *on) bool { return o.page == name.Page })
		if at < 0 {
			at, all = len(all), append(all, &on{page: name.Page})
		}
		all[at].names = append(all[at].names, name.Name)
	}
	var said []string
	for _, on := range all {
		switch {
		case len(settings) > few && on.page != "":
			said = append(said, Label(on.page))
		case len(settings) > few:
		case on.page == "":
			said = append(said, words.And(on.names))
		default: // "Height" alone could be that of anything
			said = append(said, words.And(on.names)+" in "+Label(on.page))
		}
	}
	if len(settings) <= few {
		return words.And(said)
	}
	in := ""
	if len(said) > 0 {
		in = " in " + words.And(said)
	}
	return fmt.Sprint(len(settings), " settings", in)
}

// fileWouldChange is what a settings file would change, before it does.
func fileWouldChange(settings []string) string {
	switch count := len(settings); {
	case count == 1:
		return "This changes 1 setting: " + which(settings) + "."
	case count <= few:
		return fmt.Sprintf("This changes %d settings: %s.", count, which(settings))
	}
	return "This changes " + which(settings) + "."
}
