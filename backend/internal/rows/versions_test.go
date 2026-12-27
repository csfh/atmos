package rows

import "testing"

// A version that goes on is told from where it is new, and a change in a word is told from the word.
func TestWhatIsNewAboutAVersion(t *testing.T) {
	for _, c := range []struct{ was, now, want string }{
		{"3.35.11", "3.36.4", "36.4"},
		{"7.3.10-4", "7.3.10-6", "6"},
		{"1.1.4", "1.1.8", "8"},
		{"1.9", "1.10", "10"},
		{"1.1", "1.10", "10"},
		{"1.1", "1.1.2", "2"},
		{"5.0-1", "1:5.0-1", "1:5.0-1"},
		{"2026.12.14", "2027.01.02", "2027.01.02"},
		{"r12.ab3f", "r13.c01d", "r13.c01d"},
		{"1.0+é1", "1.0+é2", "é2"},
		{"7.3.10", "7.3.11", "11"},
	} {
		if got := newer(c.was, c.now); got != c.want {
			t.Errorf("newer(%q, %q) = %q, want %q", c.was, c.now, got, c.want)
		}
	}
	for _, c := range [][2]string{{"1.1", "1.1"}, {"1.1.2", "1.1"}} {
		if got := newer(c[0], c[1]); got != "" {
			t.Errorf("newer(%q, %q) = %q, want nothing", c[0], c[1], got)
		}
	}
}
