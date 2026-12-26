package metric

import (
	"fmt"
	"slices"
	"testing"
	"time"
)

// lamp is one of several that an action changes.
func lamp(b map[string]string, try bool) Action {
	a := Action{
		Name: "b.set", Takes: []Column{TextColumn("lamp"), TextColumn("to")}, Each: "lamp",
		Run: func(_ *Host, a Args) (string, error) { b[a.Text("lamp")] = a.Text("to"); return "", nil },
		Logs: func(_ *Host, a Args) string {
			return fmt.Sprintf("%s: %s → %s", a.Text("lamp"), b[a.Text("lamp")], a.Text("to"))
		},
		Back: func(_ *Host, a Args) Args { return a.With("to", b[a.Text("lamp")]) },
	}
	if try {
		a.Undo = func(_ *Host, a Args) (func(*Host) error, error) {
			was := b[a.Text("lamp")]
			return func(*Host) error { b[a.Text("lamp")] = was; return nil }, nil
		}
	}
	return a
}

// undoable are the changes that can be undone, latest first, as the log says.
func undoable(t *testing.T, e *Engine) (ids, what []string) {
	t.Helper()
	log, err := e.host(time.Now()).Log()
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range log {
		if row["undo"] == true {
			ids = append(ids, row["id"].(string))
			what = append(what, fmt.Sprint(row["now"]))
		}
	}
	return ids, what
}

func history(t *testing.T, dir string) *Store {
	t.Helper()
	s, err := OpenStore(dir, nil)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func TestChangesAreUndoneOneAfterTheOther(t *testing.T) {
	b := &box{value: 5.0}
	e := running(t, history(t, t.TempDir()), b.level(false))
	for _, v := range []float64{10, 20, 30} {
		if err := e.Set("a.level", v); err != nil {
			t.Fatal(err)
		}
	}
	h := e.host(time.Now())
	first, _ := undoable(t, e)
	if len(first) != 1 {
		t.Fatalf("only the last can be undone: %v", first)
	}
	wants(t, h.Revert("1"), "undo that first")
	wants(t, h.Revert("99"), "not in the log")
	for _, want := range []float64{20, 10, 5} {
		ids, _ := undoable(t, e)
		if len(ids) != 1 {
			t.Fatalf("before %v: %v", want, ids)
		}
		if err := h.Revert(ids[0]); err != nil {
			t.Fatal(err)
		}
		if b.get() != want {
			t.Fatalf("it is %v, want %v", b.get(), want)
		}
		wants(t, h.Revert(ids[0]), "already undone")
	}
	if ids, _ := undoable(t, e); len(ids) != 0 {
		t.Errorf("undoing goes round: %v", ids)
	}
}

// Who sets a thing back by hand has undone it, whatever they used.
func TestWhatWasSetBackIsUndone(t *testing.T) {
	b := &box{value: 5.0}
	e := running(t, history(t, t.TempDir()), b.level(false))
	for _, v := range []float64{10, 20, 30, 10} {
		if err := e.Set("a.level", v); err != nil {
			t.Fatal(err)
		}
	}
	ids, what := undoable(t, e)
	if !slices.Equal(what, []string{"10"}) || ids[0] != "1" {
		t.Fatalf("%v %v", ids, what)
	}
	b.set(15.0)
	wants(t, e.host(time.Now()).Revert(ids[0]), "outside Atmos")
	if b.get() != 15.0 {
		t.Error("what somebody set elsewhere is gone")
	}
}

func TestAnActionIsUndoneForEachThing(t *testing.T) {
	at := map[string]string{"Hall": "red", "Desk": "red"}
	a := lamp(at, false)
	actions[a.Name] = a
	defer delete(actions, a.Name)
	e := running(t, history(t, t.TempDir()))
	for _, c := range [][2]string{{"Hall", "blue"}, {"Desk", "green"}, {"Hall", "white"}} {
		if _, err := e.Do("b.set", map[string]any{"lamp": c[0], "to": c[1]}); err != nil {
			t.Fatal(err)
		}
	}
	ids, what := undoable(t, e)
	if !slices.Equal(what, []string{"Hall: blue → white", "Desk: red → green"}) {
		t.Fatal(what)
	}
	h := e.host(time.Now())
	for _, id := range append(ids, "1") {
		if err := h.Revert(id); err != nil {
			t.Fatal(id, err)
		}
	}
	if at["Hall"] != "red" || at["Desk"] != "red" {
		t.Error(at)
	}
	if ids, what := undoable(t, e); len(ids) != 0 {
		t.Error(what)
	}
}

func TestAChangeOnTrialIsUndone(t *testing.T) {
	at := map[string]string{"Hall": "red"}
	a := lamp(at, true)
	actions[a.Name] = a
	defer delete(actions, a.Name)
	b := &box{value: 5.0}
	e := running(t, history(t, t.TempDir()), b.level(true))
	e.trialFor = time.Hour
	set := func(to string) {
		t.Helper()
		if _, err := e.Do("b.set", map[string]any{"lamp": "Hall", "to": to}); err != nil {
			t.Fatal(err)
		}
	}
	set("blue")
	set("white")
	if err := e.Set("a.level", 10.0); err != nil {
		t.Fatal(err)
	}
	ids, _ := undoable(t, e)
	h := e.host(time.Now())
	for _, id := range ids {
		if err := h.Revert(id); err != nil {
			t.Fatal(err)
		}
	}
	if trials, _ := h.Trials(); len(trials) != 0 || at["Hall"] != "red" || b.get() != 5.0 {
		t.Errorf("%v %v %v", trials, at, b.get())
	}
	if ids, what := undoable(t, e); len(ids) != 0 {
		t.Errorf("left after the trials: %v", what)
	}
	// Once it is kept, taking it back is no trial: nobody may be there to keep that.
	set("blue")
	if err := e.Keep("b.set Hall"); err != nil {
		t.Fatal(err)
	}
	ids, _ = undoable(t, e)
	if err := h.Revert(ids[0]); err != nil {
		t.Fatal(err)
	}
	if trials, _ := h.Trials(); len(trials) != 0 || at["Hall"] != "red" {
		t.Errorf("%v %v", trials, at)
	}
}

// The history of an older atmosd doesn't say what still stands.
func TestAnOlderHistoryLearnsToUndo(t *testing.T) {
	dir := t.TempDir()
	old := history(t, dir)
	for _, q := range []string{
		`alter table log drop column back`, `alter table log drop column undone`,
		`insert into log(at, name, was, now) values (1, 'a.level', '5', '10'), (2, 'a.level', '10', '20'), (3, 'a.level', '20', '10'),
			(4, 'b.set', null, 'Hall: red → blue'), (5, 'b.add', null, 'Something')`,
	} {
		if _, err := old.db.Exec(q); err != nil {
			t.Fatal(err)
		}
	}
	if err := old.Close(); err != nil {
		t.Fatal(err)
	}
	b := &box{value: 10.0}
	e := running(t, history(t, dir), b.level(false))
	ids, _ := undoable(t, e)
	if !slices.Equal(ids, []string{"1"}) {
		t.Fatalf("%v", ids)
	}
	h := e.host(time.Now())
	wants(t, h.Revert("4"), "can't be undone")
	wants(t, h.Revert("5"), "can't be undone")
	if err := h.Revert("1"); err != nil || b.get() != 5.0 {
		t.Error(err, b.get())
	}
}

// What sets a thing to what it is already takes nothing back, and hides nothing that can be.
func TestAChangeToTheSameLeavesTheOneBeforeToUndo(t *testing.T) {
	lamps := map[string]string{"A": "1"}
	a := lamp(lamps, false)
	actions[a.Name] = a
	defer delete(actions, a.Name)
	store := history(t, t.TempDir())
	e := running(t, store)
	for _, to := range []string{"2", "2"} {
		if _, err := e.Do("b.set", map[string]any{"lamp": "A", "to": to}); err != nil {
			t.Fatal(err)
		}
	}
	ids, what := undoable(t, e)
	if !slices.Equal(what, []string{"A: 1 → 2"}) {
		t.Fatalf("to undo: %q", what)
	}
	changed, err := store.Changed()
	if want := []Changed{{Name: "b.set", Of: "A", Was: "1", Now: "2", Back: `{"lamp":"A","to":"1"}`}}; err != nil || !slices.Equal(changed, want) {
		t.Fatalf("changed: %+v %v", changed, err)
	}
	if err := e.host(time.Now()).Revert(ids[0]); err != nil || lamps["A"] != "1" {
		t.Fatal(lamps, err)
	}
}

// A display that doesn't say which input it shows seems to change nothing when it goes back.
func TestWhatCantBeReadBackIsUndoneOnce(t *testing.T) {
	lamps := map[string]string{}
	a := lamp(lamps, false)
	a.Logs = func(_ *Host, a Args) string { return "A: 1 → " + a.Text("to") }
	a.Back = func(_ *Host, a Args) Args { return a.With("to", "1") }
	actions[a.Name] = a
	defer delete(actions, a.Name)
	e := running(t, history(t, t.TempDir()))
	if _, err := e.Do("b.set", map[string]any{"lamp": "A", "to": "2"}); err != nil {
		t.Fatal(err)
	}
	ids, _ := undoable(t, e)
	if err := e.host(time.Now()).Revert(ids[0]); err != nil || lamps["A"] != "1" {
		t.Fatal(lamps, err)
	}
	if ids, what := undoable(t, e); len(ids) != 0 {
		t.Fatalf("still to undo: %q", what)
	}
}
