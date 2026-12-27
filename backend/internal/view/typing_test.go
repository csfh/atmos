package view

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/words"
)

func TestWhatCanBeTypedIsSaidWithItsRange(t *testing.T) {
	usual := 524288.0
	for want, scale := range map[string]Scale{
		"Type a time up to 1 h, or 0 for never.": Times(0, 3600, 30),
		"Type a value from 0 px to 40 px.":       {Max: 40, Step: 1, Write: words.Format{Unit: " px"}},
		"Type a value from 65,536 to 2,097,152. The default is 524,288.": {
			Min: 65536, Max: 2097152, Step: 65536, Usual: &usual, Write: words.Format{Threes: true},
		},
	} {
		if got := scale.Hint(); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

func TestTheValueOfASliderCanBeTyped(t *testing.T) {
	volume := 65.0
	slide := Slide{Name: "Volume of Firefox", Value: &volume, Scale: Scale{Max: 100, Step: 1, Write: words.Format{Unit: "%"}}, Into: "volume"}
	asks := slide.Typed().Asks
	if asks.Title != "Change volume of Firefox" || asks.Fields[0].Now != "65%" || asks.Fields[0].Name != "volume" {
		t.Errorf("it asks %+v", asks)
	}
}
