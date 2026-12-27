package words

import (
	"testing"
	"time"
)

func TestLongTimesAreToldInMonthsAndYears(t *testing.T) {
	for hours, want := range map[float64]string{
		1: "1 hour", 47: "47 hours", 48: "2 days", 900: "37 days", 12_000: "16 months", 17_540: "2 years", 26_000: "2 years",
	} {
		if got := Span(hours * 3600); got != want {
			t.Errorf("Span(%v hours) = %q, want %q", hours, got, want)
		}
	}
	now := float64(time.Now().UnixMilli())
	for days, want := range map[float64]string{3: "3 d ago", 59: "59 d ago", 61: "2 months ago", 412: "13 months ago"} {
		if got := Since(now - days*86_400_000); got != want {
			t.Errorf("Since(%v days ago) = %q, want %q", days, got, want)
		}
	}
}
