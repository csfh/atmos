package metrics

import (
	"encoding/json"
	"os"
	"testing"
)

// The window reads the same file for its own test: it hides what is typed by the name.
func TestAValueThatMayBeASecretIsKnown(t *testing.T) {
	var of struct {
		Names          []string
		Values, Others [][2]string
	}
	text, err := os.ReadFile("testdata/secrets.json")
	if err == nil {
		err = json.Unmarshal(text, &of)
	}
	if err != nil || len(of.Names) == 0 || len(of.Values) == 0 || len(of.Others) == 0 {
		t.Fatalf("no examples: %v", err)
	}
	for _, name := range of.Names {
		of.Values = append(of.Values, [2]string{name, "x"})
		// Nothing isn't hidden.
		of.Others = append(of.Others, [2]string{name, ""})
	}
	for _, l := range of.Values {
		if !isSecret(l[0], l[1]) {
			t.Errorf("%s=%s would be shown", l[0], l[1])
		}
	}
	for _, l := range of.Others {
		if isSecret(l[0], l[1]) {
			t.Errorf("%s=%s would be hidden", l[0], l[1])
		}
	}
}
