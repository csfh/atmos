package arrange

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
)

// ErrMoved is a layout of other displays than there are.
var ErrMoved = errors.New("the connected displays have changed")

// Spots are where the displays are as they are written, such as `eDP-1=0x0`.
func Spots(all []Screen) []string {
	out := make([]string, len(all))
	for i, s := range all {
		out[i] = fmt.Sprintf("%s=%dx%d", s.Name, s.X, s.Y)
	}
	return out
}

// Standing is where the displays are once each is at the spot that these say.
func Standing(now []Screen, spots []string) ([]Screen, error) {
	next := make([]Screen, 0, len(now))
	for _, spot := range spots {
		name, at, _ := strings.Cut(spot, "=")
		named := func(s Screen) bool { return s.Name == name }
		i := slices.IndexFunc(now, named)
		if i < 0 || slices.ContainsFunc(next, named) {
			return nil, ErrMoved
		}
		x, y, _ := strings.Cut(at, "x")
		s := now[i]
		var err1, err2 error
		s.X, err1 = strconv.Atoi(x)
		s.Y, err2 = strconv.Atoi(y)
		if err := errors.Join(err1, err2); err != nil || max(s.X, -s.X, s.Y, -s.Y) > 100_000 {
			return nil, fmt.Errorf("%q is no place", spot)
		}
		next = append(next, s)
	}
	return next, nil
}
