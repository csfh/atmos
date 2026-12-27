package metric

import "testing"

func TestALongJournalKnowsHowThingsWereAtFirst(t *testing.T) {
	b := &box{value: 0.0}
	all := &lamps{is: map[string]string{"Hall": "red"}}
	all.offer(t, false)
	level := b.level(false).(Level)
	level.Max, level.Step = 10_000, 1
	dir := t.TempDir()
	store := history(t, dir)
	e := running(t, store, level)
	light(t, e, "Hall", "blue")
	for i := range journalLimit + 10 {
		change(t, e, "a.level", float64(i+1))
	}
	e.journal.mu.Lock()
	defer e.journal.mu.Unlock()
	kept := e.journal.all
	if n := len(kept); n > journalLimit+2 || kept[0].Of != "Hall" || *kept[1].Was != "0" || *kept[n-1].Now != "510" {
		t.Errorf("%d are kept, from %v", n, kept[0])
	}
	if saved := store.journal(); len(saved) != len(kept) {
		t.Errorf("%d are on disk, and %d here", len(saved), len(kept))
	}
}
