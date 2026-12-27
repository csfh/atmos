package arrange

import "slices"

// attach is how a group has to move to touch those that are fixed as near as can be to where it would be after `wanted`,
// without lying over any, and how far that is from there. Within `snap` of being flush at an edge or centered, it is.
func attach(fixed, group []Screen, wanted Point, snap int) (by Point, far int, ok bool) {
	for _, g := range group {
		for _, f := range fixed {
			for _, spot := range beside(f, g, wanted, snap) {
				away := square(spot.X-wanted.X) + square(spot.Y-wanted.Y)
				if (!ok || away < far) && clear(fixed, group, spot) {
					by, far, ok = spot, away, true
				}
			}
		}
	}
	return by, far, ok
}

// beside is how one gets to each side of another.
func beside(f, g Screen, wanted Point, snap int) []Point {
	var out []Point
	to := g.by(wanted)
	for _, x := range []int{f.X - g.W, f.X + f.W} {
		for _, y := range along(to.Y, g.H, f.Y, f.H, snap) {
			out = append(out, Point{x - g.X, y - g.Y})
		}
	}
	for _, y := range []int{f.Y - g.H, f.Y + f.H} {
		for _, x := range along(to.X, g.W, f.X, f.W, snap) {
			out = append(out, Point{x - g.X, y - g.Y})
		}
	}
	return out
}

// along are the places along the edge that two share.
func along(at, size, of, whole, snap int) []int {
	spots := []int{of, of + whole - size, of + (whole-size)/2}
	near := slices.MinFunc(spots, func(a, b int) int { return abs(a-at) - abs(b-at) })
	if abs(near-at) <= snap {
		return append(spots, near)
	}
	// A quarter of the smaller is enough to find the way.
	least := min(size, whole) / 4
	return append(spots, min(max(at, of-size+least), of+whole-least))
}

// clear is whether none of a group would lie over those that are fixed.
func clear(fixed, group []Screen, by Point) bool {
	return !slices.ContainsFunc(group, func(g Screen) bool { return slices.ContainsFunc(fixed, g.by(by).overlaps) })
}

func square(v int) int { return v * v }

func abs(v int) int { return max(v, -v) }
