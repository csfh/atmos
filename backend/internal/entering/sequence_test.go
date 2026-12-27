package entering

import (
	"slices"
	"testing"
)

func TestASequenceIsItsKeysAsTheListHasThem(t *testing.T) {
	for typed, want := range map[string][]string{
		"space n":   {"Space", "n"},
		"omw":       {"o", "m", "w"},
		"SPACE n x": {"Space", "n", "x"},
		"tab Up":    {"Tab", "Up"},
	} {
		if got := Sequence(typed); !slices.Equal(got, want) {
			t.Errorf("Sequence(%q) = %v, want %v", typed, got, want)
		}
	}
}
