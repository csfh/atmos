package arrange

import (
	"slices"
	"testing"
)

func screen(name string, x, y, w, h int) Screen { return Screen{name, x, y, w, h} }

func at(all []Screen) []Point {
	var out []Point
	for _, s := range all {
		out = append(out, Point{s.X, s.Y})
	}
	return out
}

func same(t *testing.T, got []Screen, want ...Point) {
	t.Helper()
	if !slices.Equal(at(got), want) {
		t.Errorf("%v, not %v", at(got), want)
	}
}

// two are a laptop of 1440 by 960, and to its right a larger screen.
func two() []Screen {
	return []Screen{screen("a", 0, 0, 1440, 960), screen("b", 1440, 0, 1920, 1080)}
}

func three() []Screen {
	return []Screen{screen("a", 0, 0, 100, 80), screen("b", 100, 0, 100, 80), screen("c", 200, 0, 100, 80)}
}

func TestAMovedDisplayGoesToTheNearestSide(t *testing.T) {
	to := func(dx, dy int) []Screen { return Moved(two(), "b", Point{dx, dy}, 60) }
	same(t, to(0, 0), Point{0, 0}, Point{1440, 0})
	same(t, to(200, 30), Point{0, 0}, Point{1440, 0})
	// To the left, and everything counts from zero again.
	same(t, to(-3300, 0), Point{1920, 0}, Point{0, 0})
	// Above, near the middle.
	same(t, to(-1700, -1000), Point{240, 1080}, Point{0, 0})
	// Flush at the bottom, and anywhere that isn't near an edge or the middle.
	same(t, to(0, -140), Point{0, 120}, Point{1440, 0})
	same(t, to(0, 300), Point{0, 0}, Point{1440, 300})
	// It can't slip past the corner.
	if y := to(0, 5000)[1].Y; y != 960 {
		t.Errorf("it is at %d", y)
	}
	same(t, Moved(two(), "gone", Point{10, 10}, 0), at(two())...)
}

func TestWhatWasBetweenOthersLeavesNoGap(t *testing.T) {
	to := func(name string, dx int) []Screen { return Moved(three(), name, Point{dx, 0}, 5) }
	same(t, to("b", 30), Point{0, 0}, Point{100, 0}, Point{200, 0})
	same(t, to("b", 100), Point{0, 0}, Point{200, 0}, Point{100, 0})
	same(t, to("b", -100), Point{100, 0}, Point{0, 0}, Point{200, 0})
	same(t, to("a", 230), Point{200, 0}, Point{0, 0}, Point{100, 0})
}

// Wherever one is dropped, none is over another or out of reach.
func TestEveryArrangementWorks(t *testing.T) {
	odd := []Screen{
		screen("a", 0, 0, 1440, 960), screen("b", 1440, -300, 1080, 1920),
		screen("c", 200, 960, 800, 600), screen("d", 2520, 0, 2560, 1440),
	}
	for _, all := range [][]Screen{two(), three(), odd} {
		for _, one := range all {
			for x := -6000; x <= 6000; x += 500 {
				for y := -3000; y <= 3000; y += 375 {
					next := Moved(all, one.Name, Point{x, y}, 40)
					if err := Fits(next); err != nil || len(next) != len(all) {
						t.Fatalf("%s by %d, %d: %v: %v", one.Name, x, y, next, err)
					}
					if least, _ := around(next); least != (Point{}) {
						t.Fatalf("%s by %d, %d begins at %v", one.Name, x, y, least)
					}
				}
			}
		}
	}
}

func TestTheArrowKeysReachEverySide(t *testing.T) {
	left := Point{-1, 0}
	all := two()
	for range 20 {
		next := Stepped(all, "b", left)
		if next == nil {
			break
		}
		all = next
	}
	if all[1].X != 0 || all[0].X != 1920 {
		t.Errorf("it is at %v", at(all))
	}
	if next := Stepped(all, "b", left); next != nil {
		t.Errorf("it goes on without end, to %v", next)
	}
	if up := Stepped(two(), "b", Point{0, -1}); up == nil || up[1].Y >= up[0].Y {
		t.Errorf("up it goes to %v", up)
	}
}

func TestALayoutIsReadAsItIsWritten(t *testing.T) {
	spots := Spots(two())
	if !slices.Equal(spots, []string{"a=0x0", "b=1440x0"}) {
		t.Errorf("it is written as %v", spots)
	}
	if got, err := Standing(two(), spots); err != nil || !slices.Equal(got, two()) {
		t.Errorf("read as %v: %v", got, err)
	}
	for _, wrong := range [][]string{{"c=0x0"}, {"a=0x0", "a=0x0"}, {"a=0"}, {"a=0x1000000"}} {
		if _, err := Standing(two(), wrong); err == nil {
			t.Errorf("%v is a layout", wrong)
		}
	}
}

func TestNoDisplaysFitTogether(t *testing.T) {
	if err := Fits(nil); err != nil {
		t.Error(err)
	}
}
