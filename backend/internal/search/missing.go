package search

import (
	"math"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// dropRepeatedMissing keeps one of the settings that this machine doesn't have for the same reason: both would say the
// same.
func dropRepeatedMissing(m machine.Machine, list []found) []found {
	type missing struct{ name, why string }
	told := map[missing]bool{}
	var out []found
	for _, f := range list {
		why := missingHere(m, f)
		if why == "" {
			out = append(out, f)
			continue
		}
		key := missing{f.name(), why}
		if !told[key] {
			told[key] = true
			out = append(out, f)
		}
	}
	return out
}

// missingHere is why this machine doesn't have a setting that a search found, or nothing. Pages and things are not missing.
func missingHere(m machine.Machine, f found) string {
	if !f.hasKey || f.isThing {
		return ""
	}
	it, ok := item(f.page, f.key)
	if !ok {
		return ""
	}
	switch it.Kind() {
	case view.Setting, view.Reading, view.Chart:
	default:
		return ""
	}
	if why := it.Why(m); why != "" {
		return words.Absent(why)
	}
	return ""
}

// putMissingLast puts settings that this machine doesn't have below those that fit as well. One that is called what is
// asked for stays above others that only have to do with it, or it would seem that there is nothing to know of it.
func putMissingLast(m machine.Machine, list []found, query string) []found {
	asked := strings.Fields(telling(query))
	called := func(f found) bool {
		return allWords(asked, func(w string) bool { return says(f.name(), w, math.MaxInt) })
	}
	isSetting := func(f found) bool { return f.hasKey && !f.isThing }
	var missing, there []found
	for _, f := range list {
		if isSetting(f) && missingHere(m, f) != "" {
			missing = append(missing, f)
		} else {
			there = append(there, f)
		}
	}
	belowPages := 0
	for belowPages < len(there) && !isSetting(there[belowPages]) {
		belowPages++
	}
	// From the last, so that those of one place keep their order.
	for _, one := range slices.Backward(missing) {

		at := belowPages
		for j, f := range slices.Backward(there) {

			if isSetting(f) && missingHere(m, f) == "" && (called(f) || !called(one)) {
				at = j + 1
				break
			}
		}
		there = slices.Insert(there, at, one)
	}
	return there
}
