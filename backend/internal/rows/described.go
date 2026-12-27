package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/words"
)

// described is what a package, an app or a service says it is, as all of them are written here: with a capital, and
// without a period, which only some have. It is empty if that is only the name once more.
func described(name, about string) string {
	about = strings.TrimSpace(about)
	// Not the period of an abbreviation, or of the last of several sentences.
	if rest, ends := strings.CutSuffix(about, "."); ends && rest != "" && !strings.Contains(rest, ". ") &&
		!strings.HasSuffix(rest, ".") && !strings.HasSuffix(rest, " ") && !strings.HasSuffix(rest, "etc") {
		about = rest
	}
	if strings.EqualFold(about, name) || strings.HasSuffix(name, "."+about) {
		return ""
	}
	// Names such as eBPF, and its own, are written as they are.
	first, _, _ := strings.Cut(about, " ")
	small := !strings.ContainsFunc(first, func(c rune) bool { return c < 'a' || c > 'z' })
	if first != name && small {
		return words.Raised(about)
	}
	return about
}
