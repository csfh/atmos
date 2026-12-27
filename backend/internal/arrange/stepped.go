package arrange

import "slices"

// Stepped is the arrangement after one goes a step to the side or up or down, as the arrow keys have it: to the next
// place that differs. It is nil if there is none that way.
func Stepped(all []Screen, name string, way Point) []Screen {
	at := slices.IndexFunc(all, func(s Screen) bool { return s.Name == name })
	if at < 0 || way == (Point{}) {
		return nil
	}
	least, most := around(all)
	now := Moved(all, name, Point{}, 0)
	long := all[at].H
	if way.X != 0 {
		long = all[at].W
	}
	step := max(long/8, 1)
	for far := step; far <= 2*max(most.X-least.X, most.Y-least.Y); far += step {
		next := Moved(all, name, Point{way.X * far, way.Y * far}, step/2)
		if !slices.Equal(next, now) && ahead(next, name, way) > ahead(now, name, way) {
			return next
		}
	}
	return nil
}

// ahead is how far one is that way, relative to the others: it has to have gone there, and not only been moved over.
func ahead(all []Screen, name string, way Point) int {
	far := 0
	for _, s := range all {
		at := (2*s.X+s.W)*way.X + (2*s.Y+s.H)*way.Y
		if s.Name == name {
			at *= 1 - len(all)
		}
		far -= at
	}
	return far
}
