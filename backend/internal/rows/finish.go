package rows

import (
	"fmt"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
)

// Finish tells entries with the same title apart, and has every question say what it is about.
func Finish(all []view.Entry) {
	tellApart(all)
	for i := range all {
		name(&all[i])
	}
}

// tellApart goes by what only some of them have in their detail, like the number of a process, or else by their place
// among them.
func tellApart(all []view.Entry) {
	same := map[string][]int{}
	// Those of a device say themselves of which.
	for i, e := range all {
		if e.Apart == "" {
			title := strings.TrimSpace(e.Title)
			same[title] = append(same[title], i)
		}
	}
	for _, like := range same {
		if len(like) > 1 {
			for n, apart := range apart(all, like) {
				all[like[n]].Apart = apart
			}
		}
	}
}

func apart(all []view.Entry, like []int) []string {
	shared := func(part string) bool {
		return !slices.ContainsFunc(like, func(i int) bool { return !slices.Contains(all[i].Detail, part) })
	}
	var own []string
	different := map[string]bool{}
	for _, i := range like {
		said := strings.Join(slices.DeleteFunc(slices.Clone(all[i].Detail), shared), ", ")
		own = append(own, said)
		if said != "" {
			different[said] = true
		}
	}
	if len(different) < len(like) {
		for n := range own {
			own[n] = fmt.Sprintf("%d of %d", n+1, len(like))
		}
	}
	return own
}

// name gives the questions of an entry their titles.
func name(e *view.Entry) {
	about := e.Name()
	if e.Slide != nil {
		e.Slide = e.Slide.Typed()
	}
	if e.Switch != nil {
		title(e.Switch.Asks, about)
	}
	for _, buttons := range [][]view.Button{e.Buttons, e.Asides} {
		for _, b := range buttons {
			title(b.Asks, about)
			if b.File != nil && b.File.Title == "" {
				b.File.Title = about
			}
		}
	}
	if e.For != nil {
		name(e.For)
	}
}

func title(asks *view.Dialog, about string) {
	if asks == nil || asks.Title != "" {
		return
	}
	asks.Title = strings.Join(view.Details(asks.Button, asks.Of, about), " ")
	if asks.Danger {
		asks.Title += "?"
	}
}
