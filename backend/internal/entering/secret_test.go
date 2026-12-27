package entering

import (
	"encoding/json"
	"os"
	"testing"
)

// atmosd is tested with the same names, which are in its own file of examples.
func TestWhatMayBeASecretIsKnownByItsName(t *testing.T) {
	var all struct {
		Names  []string
		Others [][2]string
	}
	text, err := os.ReadFile("../metrics/testdata/secrets.json")
	if err == nil {
		err = json.Unmarshal(text, &all)
	}
	if err != nil || len(all.Names) == 0 || len(all.Others) == 0 {
		t.Fatalf("no examples: %v", err)
	}
	for _, name := range all.Names {
		if !MaySecret(name) {
			t.Errorf("%s may be a secret, and is not", name)
		}
	}
	for _, other := range all.Others {
		if MaySecret(other[0]) {
			t.Errorf("%s is not a secret, and is", other[0])
		}
	}
}
