package pages

import (
	"cmp"
	"fmt"
	"strconv"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Told is a change in the words of the pages.
type Told struct {
	// Page is where it was changed.
	Page string `json:"page"`
	// What is the setting there, or what was done, and Of which of several things it was, or nothing.
	What string `json:"what"`
	Of   string `json:"of,omitempty"`
	// Was is nil where nothing says what it was.
	Was *string `json:"was,omitempty"`
	Now *string `json:"now,omitempty"`
}

// ofAtmos is what is set of Atmos itself. It has no row on a page, but a place that it shows in.
var ofAtmos = map[string]deed{
	"atmos.favorites":       {"favorites", "Pages"},
	"atmos.chart_span":      {"monitor", "Time range"},
	"atmos.compact_sidebar": {"home", "Compact sidebar"},
	"atmos.list_orders":     {"home", "Sorted lists"},
}

// Tell tells a row of atmos.changes as the pages would.
func Tell(m machine.Machine, r metric.Row) Told {
	name := r.Text("name")
	t := Told{
		Page: "changes",
		What: r.Text("what"),
		Of:   cmp.Or(r.Text("of_called"), r.Text("of")),
		Was:  end(m, r, "was"),
		Now:  end(m, r, "now"),
	}
	if place, ok := changedAt(name); ok {
		t.Page = place.Page
	}
	if t.What == "" {
		t.What = NameOf(name).Name
	}
	if own, ok := ofAtmos[name]; ok {
		t.What = own.what
	}
	// Where both are called the same, one says it.
	if t.Was != nil && t.Now != nil && *t.Was == *t.Now {
		t.Was = nil
	}
	if settings, ok := r["settings"].([]string); ok {
		count := fmt.Sprint(len(settings), " settings")
		if len(settings) == 1 {
			count = "1 setting"
		}
		t.Now = &count
	}
	return t
}

// end is what something was or is now, as it is called there.
func end(m machine.Machine, r metric.Row, which string) *string {
	said, ok := r[which+"_called"].(string)
	if !ok {
		if said, ok = r[which].(string); !ok {
			return nil
		}
		if of, known := metric.Named(r.Text("name")); known {
			if v := logged(of, said); v != nil {
				said = called(m, of, v)
			}
		}
	}
	return &said
}

// logged is a value as the log writes it, or nil when it isn't one of this metric.
func logged(m metric.Metric, text string) any {
	switch m.Kind {
	case metric.KindToggle:
		if v, err := strconv.ParseBool(text); err == nil {
			return v
		}
	case metric.KindLevel, metric.KindTimeseries:
		if v, err := strconv.ParseFloat(text, 64); err == nil {
			return v
		}
	case metric.KindChoice, metric.KindText, metric.KindFact:
		return text
	}
	return nil
}

// changedAt is where something was changed.
func changedAt(name string) (view.Place, bool) {
	if own, ok := ofAtmos[name]; ok {
		return view.Place{Page: own.page}, true
	}
	if place, _, ok := home(name); ok {
		return place, true
	}
	d, ok := deedOf(name)
	return view.Place{Page: d.page}, ok
}

// Name is what was changed: "Scale · Dell U2720Q".
func (t Told) Name() string { return view.Details(t.What, t.Of).String() }

// Title is what was changed, with the page that has it.
func (t Told) Title() string { return Label(t.Page) + ": " + t.What }

// Went is from what to what it went, and of what, as far as that can be said.
func (t Told) Went() (detail view.Detail, went *view.Went) {
	show := func(v string) string { return cmp.Or(v, "Not set") }
	switch {
	case t.Now == nil:
		return view.Details(t.Of), nil
	case t.Was == nil && t.Of == "":
		return view.Details(show(*t.Now)), nil
	case t.Was == nil:
		return view.Details(t.Of + ": " + show(*t.Now)), nil
	}
	was := show(*t.Was)
	if t.Of != "" {
		was = t.Of + ": " + was
	}
	went = &view.Went{Was: was, Now: show(*t.Now)}
	return view.Details(went.Was + view.Arrow + went.Now), went
}

// Spoken is Went for who hears it, and no arrow.
func (t Told) Spoken() string {
	detail, went := t.Went()
	if went != nil {
		return went.Was + " to " + went.Now
	}
	return detail.String()
}

// Turned is what to say of it once it was undone, or made again.
func (t Told) Turned(undone bool) string {
	known := func(v *string) bool { return v != nil && *v != "" }
	switch {
	case undone && known(t.Was):
		return "Back to " + *t.Was
	case undone:
		return "Undone"
	case known(t.Now) && t.Was != nil:
		return "Changed to " + *t.Now + " again"
	}
	return "Done again"
}
