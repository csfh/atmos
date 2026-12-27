package rows

import (
	"slices"
	"strconv"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// layouts are the tiling layouts that the ten workspaces the keys reach have, and any other that has one of its own.
var layouts = []string{"default", "dwindle", "scrolling", "floating"}

// Layouts are the workspaces, each with the tiling layout that it has.
func Layouts(m machine.Machine) []view.Entry {
	own := m.Rows("workspaces.layouts")
	numbers := []int{1, 2, 3, 4, 5, 6, 7, 8, 9, 10}
	for _, r := range own {
		if n, err := strconv.Atoi(r.Text("workspace")); err == nil {
			numbers = append(numbers, n)
		}
	}
	slices.Sort(numbers)
	numbers = slices.Compact(numbers)
	var all []view.Entry
	for _, n := range numbers {
		all = append(all, layout(strconv.Itoa(n), own))
	}
	return all
}

// layout is a workspace with the layout that it is set to, which is the default until it is set to another.
func layout(name string, own []metric.Row) view.Entry {
	now := "default"
	for _, r := range own {
		if r.Text("workspace") == name {
			now = r.Text("layout")
		}
	}
	var options []metric.Option
	for _, l := range layouts {
		options = append(options, metric.Option{Value: l, Label: words.Titled(l)})
	}
	return view.Entry{
		Key: name, Title: "Workspace " + name,
		Picks: []view.Pick{{
			Label: "Tiling layout", Now: now, Options: options, Into: "layout",
			Does: view.Run("workspaces.set_layout", view.Args{"workspace": name}, name),
		}},
	}
}
