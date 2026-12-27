package arrange

import "slices"

// around are the corners around all of them: the first at the left and top, the second at the right and bottom.
func around(all []Screen) (least, most Point) {
	for i, s := range all {
		end := Point{s.X + s.W, s.Y + s.H}
		if i == 0 {
			least, most = Point{s.X, s.Y}, end
		}
		least = Point{min(least.X, s.X), min(least.Y, s.Y)}
		most = Point{max(most.X, end.X), max(most.Y, end.Y)}
	}
	return least, most
}

// Reach is how far it is from the middle of all of them, across and down, to where any of them may go: each fits on
// every side of the others.
func Reach(all []Screen) Point {
	least, most := around(all)
	x, y := (least.X+most.X)/2, (least.Y+most.Y)/2
	far := Point{most.X - x, most.Y - y}
	for _, one := range all {
		least, most := around(without(all, one.Name))
		far.X = max(far.X, x-least.X+one.W, most.X+one.W-x)
		far.Y = max(far.Y, y-least.Y+one.H, most.Y+one.H-y)
	}
	return far
}

func without(all []Screen, name string) []Screen {
	return slices.DeleteFunc(slices.Clone(all), func(s Screen) bool { return s.Name == name })
}
