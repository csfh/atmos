package words

import (
	"cmp"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Why is the reason of a reading.
func Why(now metric.Reading) string { return cmp.Or(now.Reason, "the Atmos service gave no reason") }

// Remark is what a reading says about itself when it isn't simply there.
func Remark(now metric.Reading) string {
	switch now.State {
	case metric.Stale:
		return Sentence("Not updating: " + Why(now))
	case metric.Unavailable:
		return Absent(Why(now))
	case metric.Denied:
		return Sentence("Atmos may not read this: " + Why(now))
	case metric.Failed:
		return Sentence("Couldn't be read: " + Why(now))
	}
	return ""
}

// ListRemark is what a reading says about itself in place of a list, or above one that is old. No label in front of it
// says what it is about.
func ListRemark(now metric.Reading) string {
	switch now.State {
	case metric.Failed:
		return Sentence("This list couldn't be read: " + Why(now))
	case metric.Stale:
		return Sentence("This list may be out of date: " + Why(now))
	}
	return Remark(now)
}
