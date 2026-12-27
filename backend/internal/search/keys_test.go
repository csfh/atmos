package search

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// shortcutRows are shortcuts with their keys, as the list of them has them.
func shortcutRows() []view.Entry {
	rows := [][2]string{
		{"Select all", "Super + A"},
		{"Universal copy", "Super + C"},
		{"Tiled full screen", "Super + Ctrl + F"},
		{"Full screen", "Super + F"},
		{"Terminal", "Super + Enter"},
		{"Dismiss notification", "Super + ,"},
		{"Narrower", "Super + -"},
		{"Focus on left window", "Super + Left"},
		{"Move window", "Super + Left button"},
		{"Louder in small steps", "Alt + Volume up"},
		{"Cancel", "Esc"},
		{"Control notifications", "Super + Ctrl + ,"},
		{"Assistant", "Super + Copilot"},
	}
	out := make([]view.Entry, 0, len(rows))
	for _, r := range rows {
		out = append(out, view.Entry{Title: r[0], Keys: []string{r[1]}})
	}
	return out
}

// rowTitles are the titles of rows, in their order.
func rowTitles(rows []view.Entry, at []int) []string {
	out := []string{}
	for _, i := range at {
		out = append(out, rows[i].Title)
	}
	return out
}

// TestAShortcutIsFoundByItsKeys is the search of the list of shortcuts by the keys that were typed.
func TestAShortcutIsFoundByItsKeys(t *testing.T) {
	rows := shortcutRows()
	found := func(query string) []string { return rowTitles(rows, sought(rows, query)) }
	full := []string{"Full screen", "Tiled full screen"}
	for _, query := range []string{"super f", "super+f", "super + f", "win-f", "f super", "meta f"} {
		if got := found(query); !slices.Equal(got, full) {
			t.Errorf("%q found %v, not %v", query, got, full)
		}
	}
	want := map[string][]string{
		"super a":          {"Select all"},
		"super return":     {"Terminal"},
		"super comma":      {"Dismiss notification", "Control notifications"},
		"super minus":      {"Narrower"},
		"super+-":          {"Narrower"},
		"super arrow":      {"Focus on left window", "Move window"},
		"super left":       {"Focus on left window", "Move window"},
		"super left click": {"Move window"},
		"alt volume up":    {"Louder in small steps"},
		"escape":           {"Cancel"},
		"super copy":       {"Universal copy"},
		"super cop":        {"Assistant", "Universal copy"},
		"control":          {"Control notifications"},
		"full screen":      {"Tiled full screen", "Full screen"},
	}
	for query, titles := range want {
		if got := found(query); !slices.Equal(got, titles) {
			t.Errorf("%q found %v, not %v", query, got, titles)
		}
	}
	// A combination that is free finds nothing, and so does one that only keys could be.
	for _, query := range []string{"super shift s", "alt f4"} {
		if got := found(query); len(got) != 0 {
			t.Errorf("%q found %v, not nothing", query, got)
		}
	}
}

// TestAKeyRankIsHowWellItFits is the rank of a shortcut by keys: 0 for just these, 1 for these and more, and no rank for
// one that does not fit, while one that only begins like the keys is ranked 2 by the list and not counted as found.
func TestAKeyRankIsHowWellItFits(t *testing.T) {
	for _, c := range []struct {
		query, shortcut string
		rank            int
		ok              bool
	}{
		{"super f", "Super + F", 0, true},
		{"super f", "Super + Ctrl + F", 1, true},
		{"super a", "Super + F", 0, false},
		{"super shift s", "Super + F", 0, false},
		{"super left click", "Super + Left button", 0, true},
	} {
		chord, ok := entering.ChordOf(c.query)
		if !ok {
			t.Fatalf("%q is not a chord", c.query)
		}
		rank, found := bestRank(chord, []string{c.shortcut})
		if found != c.ok || found && rank != c.rank {
			t.Errorf("%q against %q gave %d, %v", c.query, c.shortcut, rank, found)
		}
	}
}

// TestFindOfKeysThatNothingHasSaysSo is the answer of a search for keys that no shortcut has, on a machine that has not
// read its shortcuts: nothing is found, and nothing says the keys are free, but nothing matches them.
func TestFindOfKeysThatNothingHasSaysSo(t *testing.T) {
	found := Find(machineWithShortcuts(false), "super shift s")
	if len(found.Results) != 0 || found.Free || found.None != "Nothing matches “super shift s”" {
		t.Errorf("found %+v", found)
	}
	if blank := Find(machineWithShortcuts(false), "  "); blank.None != "" {
		t.Errorf("a blank query says %q", blank.None)
	}
}

// machineWithShortcuts is a machine that has read the shortcuts, or has not.
func machineWithShortcuts(read bool) machine.Machine {
	state := metric.Pending
	if read {
		state = metric.OK
	}
	return machine.Machine{Readings: map[string]metric.Reading{"keys.shortcuts": {State: state}}}
}

// TestAFreeCombinationIsSaidToBeFreeOnlyOnceShortcutsWereRead is what a search for keys says that found nothing: that
// no shortcut uses them, once the shortcuts were read, and otherwise that nothing matches.
func TestAFreeCombinationIsSaidToBeFreeOnlyOnceShortcutsWereRead(t *testing.T) {
	none, free := nothingFound(machineWithShortcuts(true), "super shift s")
	if none != "No desktop shortcut uses Super + Shift + S" || !free {
		t.Errorf("read: %q, %v", none, free)
	}
	none, free = nothingFound(machineWithShortcuts(false), "super shift s")
	if none != "Nothing matches “super shift s”" || free {
		t.Errorf("not read: %q, %v", none, free)
	}
	none, free = nothingFound(machineWithShortcuts(true), "  control sound ")
	if none != "Nothing matches “control sound”" || free {
		t.Errorf("words: %q, %v", none, free)
	}
}

func TestNothingFoundLeadsToThePackages(t *testing.T) {
	found := Find(machineWithShortcuts(false), " zzz ")
	if found.Instead == nil || found.Instead.Place.Find != "zzz" {
		t.Fatalf("it leads to %v", found.Instead)
	}
	if of, ok := item(found.Instead.Place.Page, found.Instead.Place.Key); !ok || !of.Searchable() {
		t.Errorf("there is nothing to search at %v", found.Instead.Place)
	}
}
