package entering

import (
	"strconv"
	"strings"
	"unicode"
)

// readTime reads a time in seconds: "7", "7 min", "90 s", "1 h 20", or "1.5 h". A number with no unit takes the one that
// comes after it, so "1 h 20" is 80 minutes.
func readTime(text string) (float64, bool) {
	if text == "never" || text == "off" {
		return 0, true
	}
	rest := strings.TrimSpace(strings.ReplaceAll(text, ",", "."))
	var seconds float64
	found := false
	unit := 3600.0
	for rest != "" {
		end := strings.IndexFunc(rest, func(r rune) bool { return !isDigit(r) && r != '.' })
		if end < 0 {
			end = len(rest)
		}
		number, after := rest[:end], strings.TrimLeft(rest[end:], " \t")
		end = strings.IndexFunc(after, func(r rune) bool { return !unicode.IsLetter(r) })
		if end < 0 {
			end = len(after)
		}
		word := after[:end]
		var ok bool
		if unit, ok = unitWord(word, unit); !ok {
			return 0, false
		}
		n, err := strconv.ParseFloat(number, 64)
		if err != nil {
			return 0, false
		}
		seconds += n * unit
		found = true
		rest = strings.TrimLeft(after[end:], " \t")
	}
	return seconds, found
}

func isDigit(r rune) bool { return r >= '0' && r <= '9' }

// unitWord is the length in seconds of a unit that is written after a number. Without one it is the rest of the last one.
func unitWord(word string, last float64) (float64, bool) {
	switch word {
	case "h", "hr", "hrs", "hour", "hours":
		return 3600, true
	case "m", "min", "mins", "minute", "minutes":
		return 60, true
	case "s", "sec", "secs", "second", "seconds":
		return 1, true
	case "":
		return last / 60, true
	}
	return 0, false
}
