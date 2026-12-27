package metric

import (
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"
)

func TestTheJournalOutlivesAtmosd(t *testing.T) {
	b := &box{value: 5.0}
	dir := t.TempDir()
	store := history(t, dir)
	e := running(t, store, b.level(false))
	secret := map[string]string{"KEY": "old"}
	Offer(Action{
		Name: "b.keep", Takes: []Column{TextColumn("to")},
		Changes: func(*Host, Args) (Effect, error) {
			return Effect{Of: "KEY", Undo: Back("b.keep", Args{"to": secret["KEY"]}), Secret: true}, nil
		},
		Run: func(_ *Host, a Args) (string, error) { secret["KEY"] = a.Text("to"); return "", nil },
	})
	defer delete(actions, "b.keep")
	change(t, e, "a.level", 10.0, 20.0)
	if _, err := e.Undo(""); err != nil {
		t.Fatal(err)
	}
	if _, err := e.Do("b.keep", map[string]any{"to": "swordfish"}); err != nil {
		t.Fatal(err)
	}
	var written int
	if err := store.db.QueryRow(`select count(*) from journal where change like '%swordfish%' or change like '%old%'`).Scan(&written); err != nil || written != 0 {
		t.Errorf("a secret is on disk: %d %v", written, err)
	}
	if rows, err := e.host(time.Now()).Journal(); err != nil || strings.Contains(fmt.Sprint(rows), "swordfish") {
		t.Errorf("a secret is in the list: %v %v", rows, err)
	}
	// Here it can still be undone.
	if _, err := e.Undo(""); err != nil || secret["KEY"] != "old" {
		t.Error(secret, err)
	}
	if _, err := e.Redo(""); err != nil {
		t.Error(err)
	}
	if err := store.Close(); err != nil {
		t.Fatal(err)
	}
	e = running(t, history(t, dir), b.level(false))
	if got := told(t, e); !slices.Equal(got, []string{"b.keep KEY", "a.level: 10 → 20 (undone)", "a.level: 5 → 10"}) {
		t.Errorf("%q", got)
	}
	if _, err := e.Undo(""); err != nil || b.get() != 5.0 {
		t.Error(b.get(), err)
	}
}

// Atmos 0.4 had a log that was only text.
func TestTheOldLogIsTakenOver(t *testing.T) {
	dir := t.TempDir()
	old := history(t, dir)
	for _, q := range []string{
		`create table log(id integer primary key, at int, name text, was, now, back text, undone int)`,
		`create table names(name text, value text, label text, primary key(name, value)) without rowid`,
		`insert into log(id, at, name, was, now, back, undone) values (1, 1, 'a.level', '5', '10', null, null),
			(2, 2, 'a.level', '10', '20', null, 3), (3, 3, 'a.level', '20', '10', null, 3),
			(4, 4, 'b.set', null, 'Hall: red → blue', '{"lamp":"Hall","to":"red"}', null), (5, 5, 'b.add', null, 'Something', null, null),
			(6, 6, 'b.set', null, 'Desk: taken back', null, null), (7, 7, 'b.on', null, 'Mail: On', null, null)`,
		`insert into names values ('a.level', '5', 'Five')`,
	} {
		if _, err := old.db.Exec(q); err != nil {
			t.Fatal(err)
		}
	}
	if err := old.Close(); err != nil {
		t.Fatal(err)
	}
	b := &box{value: 10.0}
	hall := &lamps{is: map[string]string{"Hall": "blue"}}
	hall.offer(t, false)
	level := b.level(false).metric()
	store, err := OpenStore(dir, []Metric{level})
	if err != nil {
		t.Fatal(err)
	}
	e := running(t, store, b.level(false))
	want := []string{"b.on Mail: Off → On", "b.add Something", "b.set Hall: red → blue", "a.level: 10 → 20 (undone)", "a.level: 5 → 10"}
	if got := told(t, e); !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
	if got := marked(t, e, "was_called", "Five"); !slices.Equal(got, []string{"1"}) {
		t.Errorf("called: %v", got)
	}
	for range 2 {
		if _, err := e.Undo(""); err != nil {
			t.Fatal(err)
		}
	}
	if b.get() != 5.0 || hall.get("Hall") != "red" {
		t.Error(b.get(), hall.is)
	}
	_, err = e.Undo("5")
	wants(t, err, "can't be undone")
}
