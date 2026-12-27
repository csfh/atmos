package rows

import (
	"cmp"
	"slices"
	"sort"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Crashed are the programs that crashed, and whether one is told when that happens. Those that did so most often come
// first, and where that is equal the latest.
func Crashed(m machine.Machine) []view.Entry {
	silent := m.Off("tweaks.crash_reports")
	all := slices.Clone(m.Rows("diagnostics.crashes"))
	slices.SortStableFunc(all, func(a, b metric.Row) int { return cmp.Compare(b.Number("times"), a.Number("times")) })
	// The place of each among the names, in the order of their letters, which keeps it where it is as crashes come.
	var names []string
	for _, r := range all {
		names = append(names, strings.ToLower(r.Text("name")))
	}
	slices.Sort(names)
	var out []view.Entry
	for _, r := range all {
		x := strings.ToLower(r.Text("name"))
		place := sort.Search(len(names), func(i int) bool { return names[i] >= x })
		out = append(out, crash(r, silent, place))
	}
	return out
}

func crash(r metric.Row, silent bool, place int) view.Entry {
	name := r.Text("name")
	e := view.Entry{
		Key: name, Title: name, Weight: -float64(place),
		Detail: view.Details(lastCrash(r), r.Text("path")), Value: crashCount(r.Number("times")),
	}
	if r.Number("times") > 0 {
		e.Buttons = []view.Button{press("Diagnose", view.Run("diagnostics.diagnose_crash", view.Args{"name": name}, name))}
	}
	if silent {
		e.Switch = locked("Notify", "Turn on Notify me about crashes on the Tweaks page first.")
		return e
	}
	e.Switch = flips("Notify", r.Flag("notify"), func(on bool) view.Call {
		return view.Run("diagnostics.notify_crashes", view.Args{"name": name, "on": on}, name)
	})
	return e
}

// lastCrash is when a program last crashed, if atmosd knows.
func lastCrash(r metric.Row) string {
	if at, ok := r["last"].(float64); ok {
		return "Last crash " + words.Since(at)
	}
	return ""
}

// crashCount is how many times a program crashed.
func crashCount(times float64) string {
	switch times {
	case 0:
		return "No crashes"
	case 1:
		return "1 crash"
	}
	return words.Count(times) + " crashes"
}
