// Package arrange is how displays sit beside each other, and where one goes that is moved.
package arrange

// Screen is where a display is among the others, in points: pixels after its scale.
type Screen struct {
	Name string `json:"name"`
	X    int    `json:"x"`
	Y    int    `json:"y"`
	W    int    `json:"w"`
	H    int    `json:"h"`
}

// Point is a place, or how far it is to one.
type Point struct {
	X int `json:"x"`
	Y int `json:"y"`
}

func (s Screen) by(p Point) Screen {
	s.X, s.Y = s.X+p.X, s.Y+p.Y
	return s
}

// shared is how far two reach over each other to the side and down. At zero they are flush, and below that apart.
func (s Screen) shared(o Screen) (across, down int) {
	along := func(a, aw, b, bw int) int { return min(a+aw, b+bw) - max(a, b) }
	return along(s.X, s.W, o.X, o.W), along(s.Y, s.H, o.Y, o.H)
}

func (s Screen) overlaps(o Screen) bool {
	across, down := s.shared(o)
	return across > 0 && down > 0
}

// touches is whether the pointer can go from one to the other.
func (s Screen) touches(o Screen) bool {
	across, down := s.shared(o)
	return across == 0 && down > 0 || down == 0 && across > 0
}
