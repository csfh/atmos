package words

import "testing"

func TestAnEmptyFieldIsAskedForAsPeopleWould(t *testing.T) {
	for label, says := range map[string]string{
		"Name":        "Enter a name",
		"Keys":        "Enter the keys",
		"Minutes":     "Enter the minutes",
		"Text":        "Enter the text",
		"Git address": "Enter a Git address",
	} {
		if got := Missing(label); got != says {
			t.Errorf("Missing(%q) = %q, want %q", label, got, says)
		}
	}
}
