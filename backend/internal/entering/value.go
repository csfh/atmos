package entering

import (
	"math"
	"strconv"
	"strings"
	"unicode"

	"github.com/csfh/atmos/backend/internal/view"
)

// Read is what somebody typed for a value of a slider, whether the slider can have it or not. "7 min", "85%", "1,5 hours",
// "never". A time without a unit is in minutes.
func Read(s view.Scale, text string) (float64, bool) {
	text = strings.ToLower(strings.TrimSpace(text))
	var v float64
	var ok bool
	if s.Write.Time {
		v, ok = readTime(text)
	} else {
		v, ok = readNumber(s, text)
	}
	return v, ok && !math.IsNaN(v) && !math.IsInf(v, 0)
}

// readNumber reads a number that may have the unit of the slider after it, as the page writes it.
func readNumber(s view.Scale, text string) (float64, bool) {
	unit := unitOf(s)
	number := strings.TrimSuffix(text, unit)
	if unit == "×" {
		number = strings.TrimRight(number, "x")
	}
	// Counts have their digits in threes. Elsewhere a comma is what many have for a point.
	point := "."
	if s.Write.Threes {
		point = ""
	}
	number = strings.ReplaceAll(strings.ReplaceAll(strings.TrimSpace(number), ",", point), "−", "-")
	v, err := strconv.ParseFloat(number, 64)
	if err != nil {
		return 0, false
	}
	// It is told in percent, and is a part. Only the percent of an opacity is kept as a multiple of 100.
	if s.Write.Times != 0 && unit == "%" {
		v /= s.Write.Times
	}
	return v, true
}

// unitOf is what stands after the number of a slider, as its highest value is written: "%", "px", or "°C" with the space
// it needs. Lower case, as what is typed is.
func unitOf(s view.Scale) string {
	written := strings.ToLower(s.Write.Write(s.Max))
	return strings.TrimLeftFunc(written, func(r rune) bool { return !unicode.IsLetter(r) && !strings.ContainsRune("%×/°", r) })
}
