package metrics

import (
	"encoding/json"
	"testing"
)

// Hyprland tells a switch as a flag, as a number, or as two of them that are zero while it is off.
func TestWhatHyprlandCallsOn(t *testing.T) {
	for said, want := range map[string]bool{
		`{"bool": true}`: true, `{"bool": false}`: false, `{"int": 1}`: true, `{"int": 0}`: false,
		`{"vec2": [1, 1]}`: true, `{"vec2": [0, 0]}`: false, `{}`: false,
	} {
		var a hyprAnswer
		if err := json.Unmarshal([]byte(said), &a); err != nil || a.flag() != want {
			t.Errorf("%s: %v, %v", said, a.flag(), err)
		}
	}
}
