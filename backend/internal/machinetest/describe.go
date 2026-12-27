package machinetest

import (
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
)

// Describe is all that entries say and do, in lines that people can read.
func Describe(all []view.Entry) string {
	var out strings.Builder
	for _, e := range all {
		write(&out, e)
	}
	return out.String()
}

// write is an entry in lines that people can read, without what it doesn't have.
func write(out *strings.Builder, e view.Entry) {
	if e.Heading != nil {
		fmt.Fprintln(out, "# "+e.Heading.Title)
	}
	fmt.Fprintln(out, "- "+e.Key)
	say := func(what, text string) {
		if text != "" {
			fmt.Fprintf(out, "  %s: %s\n", what, text)
		}
	}
	say("title", e.Title)
	say("apart", e.Apart)
	say("detail", e.Detail.String())
	if e.Went != nil {
		say("went", e.Went.Was+" > "+e.Went.Now)
	}
	say("code", e.Code)
	say("value", e.Value)
	say("newer", e.Newer)
	if e.Amount != nil {
		say("amount", "["+*e.Amount+"]")
	}
	say("exact", e.Exact)
	say("keys", strings.Join(e.Keys, " | "))
	say("copies", e.Copies)
	say("is", flags(map[string]bool{
		"1placed": e.Placed, "2explains": e.Explains, "3version": e.Version, "4alert": e.Alert, "6moves": e.Moves != nil,
		"7hidden": e.Hidden, "8later": e.Later,
	}))
	if e.Mark != nil {
		fmt.Fprintf(out, "  mark: %s %s\n", e.Mark.Kind, e.Mark.Of)
	}
	if e.Level != nil {
		say("level", fmt.Sprintf("%.3f", *e.Level))
	}
	writeControls(out, say, e)
	if e.For != nil {
		out.WriteString("  for all:\n")
		write(out, *e.For)
	}
}

func writeControls(out *strings.Builder, say func(what, text string), e view.Entry) {
	if s := e.Switch; s != nil && s.Waits != "" {
		say("switch", s.Label+" waits: "+s.Waits)
	} else if s != nil {
		say("switch", fmt.Sprintf("%s %v -> %s / %s", s.Label, s.On, call(s.Turns), call(s.Back)))
	}
	for _, p := range e.Picks {
		say("pick", p.Label+" = "+p.Now)
		for _, o := range p.Options {
			does, other := p.Other[o.Value]
			if !other {
				does = p.Does.With(p.Into, o.Value)
			}
			say("  option", fmt.Sprintf("%s | %s | %s -> %s", o.Value, o.Label, o.About, call(does)))
		}
	}
	if s := e.Slide; s != nil {
		value := "None"
		if s.Value != nil {
			value = fmt.Sprintf("Some(%v)", *s.Value)
		}
		say("slide", fmt.Sprintf("%s | %s | %s %s | %v %v %v -> %s", s.Label, s.Name, value, s.None,
			s.Scale.Min, s.Scale.Max, s.Scale.Step, call(s.Does)))
		if s.Mute != nil {
			say("mute", fmt.Sprintf("%v -> %s", s.Mute.On, call(s.Mute.Turns)))
		}
	}
	if e.Leads != nil {
		say("leads", strings.Join([]string{e.Leads.Page, e.Leads.Key, e.Leads.Entry, e.Leads.Find}, " | "))
	}
	say("tells", strings.Join(e.Tells, " | "))
	if e.Switch != nil && e.Switch.Asks != nil {
		say("first", ask(e.Switch.Asks))
	}
	for _, b := range e.Buttons {
		button(out, "button", b)
	}
	for _, b := range e.Asides {
		button(out, "aside", b)
	}
}

func button(out *strings.Builder, kind string, b view.Button) {
	does := "copy " + b.Copies
	if b.Does != nil {
		does = call(*b.Does)
	}
	fmt.Fprintf(out, "  %s: %s -> %s%s\n", kind, b.Label, does, map[bool]string{true: " danger"}[b.Danger])
	if b.Waits != "" {
		fmt.Fprintln(out, "    waits: "+b.Waits)
	}
	if b.Asks != nil {
		fmt.Fprintln(out, "    asks: "+ask(b.Asks))
		for _, f := range b.Asks.Fields {
			fmt.Fprintf(out, "    field: %s | %s | %s", f.Name, f.Label, f.Example)
			if said := flags(map[string]bool{"1secret": f.Secret, "2optional": f.Optional, "3long": f.Long, "4named": f.Named}); said != "" {
				out.WriteString(" " + said)
			}
			out.WriteByte('\n')
		}
	}
	if b.File != nil {
		fmt.Fprintf(out, "    file: %s %v %s\n", b.File.Kind, b.File.Endings, b.File.Name)
	}
}

func ask(d *view.Dialog) string { return d.Title + " | " + d.Body }

func call(c view.Call) string { return c.String() + " [" + c.Key + "]" }

// flags are the names of those that are so, in the order of the number before each.
func flags(all map[string]bool) string {
	var out []string
	for _, name := range slices.Sorted(maps.Keys(all)) {
		if all[name] {
			out = append(out, name[1:])
		}
	}
	return strings.Join(out, " ")
}
