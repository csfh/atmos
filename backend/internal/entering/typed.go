package entering

import (
	"errors"
	"fmt"

	"github.com/csfh/atmos/backend/internal/view"
)

// Typed is what was typed for a value of a slider, as the nearest value that the slider can have. Otherwise why not, as a
// sentence without its full stop, which says what to type instead.
func Typed(s view.Scale, text string) (float64, error) {
	v, ok := Read(s, text)
	if !ok {
		if s.Write.Time {
			return 0, errors.New("Type a time, such as 7 min or 1 h 20 min")
		}
		return 0, fmt.Errorf("Type a number, such as %s", s.Write.Write(s.Middle()))
	}
	// Not what is off by the last digit of what the page says.
	if v < s.Min-s.Step/2 {
		return 0, fmt.Errorf("The lowest value is %s", s.Write.Write(s.Min))
	}
	if v > s.Max+s.Step/2 {
		most := "highest value"
		if s.Write.Time {
			most = "longest time"
		}
		return 0, fmt.Errorf("The %s is %s", most, s.Write.Write(s.Max))
	}
	return s.Snap(v), nil
}
