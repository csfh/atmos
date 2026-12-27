package metric

import (
	"slices"
	"testing"
)

// A slider that is dragged, or a switch that is flipped back.
func TestChangesThatFollowAtOnceAreOne(t *testing.T) {
	b := &box{value: 5.0}
	all := &lamps{is: map[string]string{"Hall": "red", "Desk": "red"}}
	all.offer(t, false)
	e := running(t, nil, b.level(false))
	for _, v := range []float64{10, 20, 30} {
		if err := put(e, "a.level", v); err != nil {
			t.Fatal(err)
		}
	}
	paint := func(lamp, to string) Done {
		t.Helper()
		done, err := e.Do("b.set", map[string]any{"lamp": lamp, "to": to})
		if err != nil {
			t.Fatal(err)
		}
		return done
	}
	paint("Hall", "blue")
	paint("Hall", "white")
	paint("Desk", "blue")
	if got := told(t, e); !slices.Equal(got, []string{"b.set Desk: red → blue", "b.set Hall: red → white", "a.level: 5 → 30"}) {
		t.Fatalf("%q", got)
	}
	if done := paint("Desk", "red"); done.Change != nil {
		t.Errorf("nothing is another way, but %v", done)
	}
	if done := paint("Hall", "white"); done.Change != nil {
		t.Errorf("nothing changed, but %v", done)
	}
	for range 2 {
		if _, err := e.Undo(""); err != nil {
			t.Fatal(err)
		}
	}
	if b.get() != 5.0 || all.get("Hall") != "red" {
		t.Error(b.get(), all.is)
	}
}
