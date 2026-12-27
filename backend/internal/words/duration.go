package words

import (
	"fmt"
	"math"
	"strings"
	"time"
)

const day = 86_400

// months is from where on a time is told in months: nobody knows how long 412 days are.
const months = 60 * day

// Duration is the two largest parts of a time: "45 s", "5 min", "1 h 20 min", "3 d 4 h".
func Duration(seconds float64) string {
	parts := durationParts(seconds)
	return strings.Join(parts[:min(2, len(parts))], " ")
}

// durationParts are the largest part of a time and the one after that, which is left out if there is none of it.
func durationParts(seconds float64) []string {
	s := int(math.Round(max(seconds, 0)))
	all := []struct {
		n    int
		unit string
	}{{s / day, "d"}, {s % day / 3600, "h"}, {s % 3600 / 60, "min"}, {s % 60, "s"}}
	for i, part := range all {
		if part.n == 0 {
			continue
		}
		said := []string{fmt.Sprint(part.n, " ", part.unit)}
		if i+1 < len(all) && all[i+1].n > 0 {
			said = append(said, fmt.Sprint(all[i+1].n, " ", all[i+1].unit))
		}
		return said
	}
	return []string{"0 s"}
}

// Span is a long time in one word that people know: "5 hours", "20 days", "16 months", "3 years".
func Span(seconds float64) string {
	days := max(seconds, 0) / day
	n, unit := days/365.25, "year"
	switch {
	case days < 2:
		n, unit = days*24, "hour"
	case seconds < months:
		n, unit = days, "day"
	case days < 730.5:
		n, unit = days/30.4375, "month"
	}
	// Only what has passed counts: almost three years are two.
	n = math.Floor(n + 1e-6)
	if n != 1 {
		unit += "s"
	}
	return whole(n) + " " + unit
}

// Since is how long ago a moment was, in Unix milliseconds.
func Since(moment float64) string {
	ago := float64(time.Now().UnixMilli())/1000 - moment/1000
	// One part is enough here.
	switch {
	case ago < -1:
		return "in " + durationParts(-ago)[0]
	case ago < 60:
		return "Just now"
	case ago < months:
		return durationParts(ago)[0] + " ago"
	}
	return Span(ago) + " ago"
}

// Clock is a time as recorders show it: "0:07", "12:30", "1:02:09".
func Clock(seconds float64) string {
	all := int(seconds)
	if hours := all / 3600; hours > 0 {
		return fmt.Sprintf("%d:%02d:%02d", hours, all/60%60, all%60)
	}
	return fmt.Sprintf("%d:%02d", all/60, all%60)
}
