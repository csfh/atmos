package arrange

import "slices"

// Moved is the arrangement after one is moved by this much, in the same order and from zero. It goes to the nearest
// place where all can be reached.
func Moved(all []Screen, name string, wanted Point, snap int) []Screen {
	at := slices.IndexFunc(all, func(s Screen) bool { return s.Name == name })
	if at < 0 {
		return all
	}
	var next []Screen
	least := 0
	for _, others := range kept(without(all, name)) {
		by, far, ok := attach(others, all[at:at+1], wanted, snap)
		if !ok || next != nil && far >= least {
			continue
		}
		placed := append(slices.Clone(others), all[at].by(by))
		if _, rest := reached(placed); len(rest) == 0 {
			next, least = placed, far
		}
	}
	if next == nil {
		return all
	}
	return ordered(all, next)
}

// kept are the ways that the others can stand once one is gone. Between them it holds them together, so away from there
// they have to close up, to either side.
func kept(others []Screen) [][]Screen {
	ways := [][]Screen{others}
	for first := range others {
		from := slices.Clone(others)
		from[0], from[first] = from[first], from[0]
		ways = append(ways, closed(from))
	}
	return ways
}

// closed has no gaps left that one leaves behind that was between others. The first stays where it is.
func closed(all []Screen) []Screen {
	found, rest := reached(all)
	for len(rest) > 0 {
		group, others := reached(rest)
		by, _, ok := attach(found, group, Point{}, 0)
		if !ok {
			break
		}
		for _, s := range group {
			found = append(found, s.by(by))
		}
		rest = others
	}
	return found
}

// ordered are the displays in the order that they had, with their first corner at zero.
func ordered(all, next []Screen) []Screen {
	least, _ := around(next)
	out := make([]Screen, 0, len(all))
	for _, s := range all {
		for _, n := range next {
			if n.Name == s.Name {
				out = append(out, n.by(Point{-least.X, -least.Y}))
			}
		}
	}
	return out
}
