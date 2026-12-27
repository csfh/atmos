package view

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/words"
)

// Hint is what can be typed for a value, and what it is unless somebody changes it: "Type a value from 0% to 100%. The
// default is 60%." or "Type a time up to 1 h, or 0 for never."
func (s Scale) Hint() string {
	low, high := s.Write.Write(s.Min), s.Write.Write(s.Max)
	hint := fmt.Sprintf("Type a value from %s to %s.", low, high)
	if s.Write.Time && s.Min == 0 {
		hint = fmt.Sprintf("Type a time up to %s, or 0 for never.", high)
	}
	if s.Usual != nil {
		hint += fmt.Sprintf(" The default is %s.", s.Write.Write(*s.Usual))
	}
	return hint
}

// Typed is the slider with a dialog to type its value in, which is called after what it sets.
func (s Slide) Typed() *Slide {
	now := ""
	if s.Value != nil {
		now = s.Scale.Write.Write(*s.Value)
	}
	s.Asks = &Dialog{
		Title: "Change " + words.Within(s.Name), Body: s.Scale.Hint(), Button: "Change",
		Fields: []Field{{Name: s.Into, Now: now}},
	}
	return &s
}
