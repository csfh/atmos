package metrics

import (
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func opt(value, label string) Option { return Option{Value: value, Label: label} }

// lowered is a label inside of a sentence. A name such as Wi-Fi or DNS stays as it is.
func lowered(label string) string {
	first, _, _ := strings.Cut(label, " ")
	if rest := first[min(1, len(first)):]; rest != strings.ToLower(rest) {
		return label
	}
	return strings.ToLower(label[:min(1, len(label))]) + label[min(1, len(label)):]
}

// options makes them from pairs of a value and what it is called.
func options(pairs ...string) []Option {
	var out []Option
	for pair := range slices.Chunk(pairs, 2) {
		out = append(out, Option{Value: pair[0], Label: pair[1]})
	}
	return out
}

// always is Find for options that are the same on every machine.
func always(pairs ...string) func(*Host) ([]Option, error) {
	return func(*Host) ([]Option, error) { return options(pairs...), nil }
}

// withOption adds what is set now, if it isn't offered.
func withOption(all []Option, value, label string) []Option {
	if slices.ContainsFunc(all, func(o Option) bool { return o.Value == value }) {
		return all
	}
	return append(all, Option{Value: value, Label: label})
}
