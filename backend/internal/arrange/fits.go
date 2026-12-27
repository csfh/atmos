package arrange

import (
	"errors"
	"fmt"
)

// Fits says why displays can't be like this. The pointer goes from one to the next where they touch.
func Fits(all []Screen) error {
	for i, s := range all {
		for _, o := range all[i+1:] {
			if s.overlaps(o) {
				return fmt.Errorf("%s and %s would overlap", s.Name, o.Name)
			}
		}
	}
	if _, rest := reached(all); len(rest) > 0 {
		return errors.New("each display must touch another one")
	}
	return nil
}
