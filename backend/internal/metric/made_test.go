package metric

import (
	"slices"
	"strings"
	"sync"
	"testing"
	"time"
)

// What changed can depend on both ends, which are those of all that followed each other at once.
func TestAChangeIsToldByBothItsEnds(t *testing.T) {
	all := &lamps{is: map[string]string{"Hall": "red dim"}}
	all.offer(t, false)
	b := actions["b.set"]
	b.Between = func(was, now string, words Words) Words {
		color, from, _ := strings.Cut(was, " ")
		if other, to, _ := strings.Cut(now, " "); other == color {
			return Words{"Brightness", from, to}
		}
		return words
	}
	actions["b.set"] = b
	e := running(t, nil)
	paint := func(to, what, was, now string) {
		t.Helper()
		done, err := e.Do("b.set", map[string]any{"lamp": "Hall", "to": to})
		if row := done.Change; err != nil || row.Text("what") != what || row.Text("was_called") != was || row.Text("now_called") != now {
			t.Errorf("%s: %v, %v", to, row, err)
		}
	}
	paint("blue dim", "", "", "")
	paint("red bright", "Brightness", "dim", "bright")
	apart(e)
	paint("blue bright", "", "", "")
}

// What a headset is called can't be asked once it is unplugged. It is known from when it was chosen.
func TestTheJournalKeepsWhatWasChosenByName(t *testing.T) {
	var mu sync.Mutex
	at := "usb-1"
	all := []Option{{Value: "usb-1", Label: "Headset"}, {Value: "pci-2", Label: "Speakers"}, {Value: "same", Label: "same"}}
	dir := t.TempDir()
	output := Choice{
		Name: "a.output", On: Every(time.Hour), Keep: NoHistory,
		Find:  func(*Host) ([]Option, error) { mu.Lock(); defer mu.Unlock(); return slices.Clone(all), nil },
		Read:  func(*Host) (string, error) { mu.Lock(); defer mu.Unlock(); return at, nil },
		Write: func(_ *Host, to string) error { mu.Lock(); defer mu.Unlock(); at = to; return nil },
	}
	store := history(t, dir)
	first := running(t, store, output)
	if err := put(first, "a.output", "pci-2"); err != nil {
		t.Fatal(err)
	}
	if err := store.Close(); err != nil {
		t.Fatal(err)
	}
	mu.Lock()
	all = all[1:]
	mu.Unlock()
	e := running(t, history(t, dir), output)
	rows, err := e.host(time.Now()).Journal()
	if err != nil || len(rows) != 1 || rows[0]["was_called"] != "Headset" || rows[0]["now_called"] != "Speakers" {
		t.Errorf("%v %v", rows, err)
	}
	wants(t, put(e, "a.output", "usb-1"), "Headset is no longer available")
	done, err := e.Set("a.output", "same")
	if err != nil || done.Change["now_called"] != nil {
		t.Errorf("%v %v", done, err)
	}
}

// What is in use without being offered has a name in the journal, too.
func TestWhatIsNotOfferedHasAName(t *testing.T) {
	at := "gone"
	e := running(t, history(t, t.TempDir()), Choice{
		Name: "a.theme", On: Every(time.Hour), Keep: NoHistory, Called: strings.ToUpper,
		Find:  func(*Host) ([]Option, error) { return []Option{{Value: "new", Label: "New one"}}, nil },
		Read:  func(*Host) (string, error) { return at, nil },
		Write: func(_ *Host, to string) error { at = to; return nil },
	})
	done, err := e.Set("a.theme", "new")
	if err != nil || done.Change["was_called"] != "GONE" || done.Change["now_called"] != "New one" {
		t.Errorf("%v %v", done, err)
	}
}
