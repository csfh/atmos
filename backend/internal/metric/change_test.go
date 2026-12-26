package metric

import (
	"context"
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// box is a machine with one setting. stuck ignores changes; late takes them after a while.
type box struct {
	mu    sync.Mutex
	value any
	stuck bool
	late  time.Duration
	wrote int
}

func (b *box) get() any { b.mu.Lock(); defer b.mu.Unlock(); return b.value }
func (b *box) set(v any) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.wrote++
	if b.stuck {
		return nil
	}
	if b.late > 0 {
		time.AfterFunc(b.late, func() { b.mu.Lock(); b.value = v; b.mu.Unlock() })
		return nil
	}
	b.value = v
	return nil
}

func (b *box) level(try Trial) Definition {
	return Level{
		Name: "a.level", Unit: Percent, Max: 100, Step: 5, On: Every(time.Hour), Trial: try, Keep: NoHistory,
		Read:  func(*Host) (float64, error) { return b.get().(float64), nil },
		Write: func(_ *Host, v float64) error { return b.set(v) },
	}
}

func running(t *testing.T, store *Store, all ...Definition) *Engine {
	t.Helper()
	var metrics []Metric
	for _, d := range all {
		if err := Verify(d.metric()); err != nil {
			t.Fatal(err)
		}
		metrics = append(metrics, d.metric())
	}
	e := NewEngine(metrics, t.TempDir(), store)
	e.settleFor, e.trialFor = 300*time.Millisecond, 150*time.Millisecond
	ctx, stop := context.WithCancel(context.Background())
	done := make(chan struct{})
	go func() { defer close(done); e.Run(ctx) }()
	t.Cleanup(func() { stop(); <-done })
	return e
}

func eventually(t *testing.T, what string, ok func() bool) {
	t.Helper()
	for deadline := time.Now().Add(5 * time.Second); !ok(); time.Sleep(time.Millisecond) {
		if time.Now().After(deadline) {
			t.Fatalf("never: %s", what)
		}
	}
}

func wants(t *testing.T, err error, part string) {
	t.Helper()
	if err == nil || !strings.Contains(err.Error(), part) {
		t.Errorf("want an error with %q, got %v", part, err)
	}
}

func TestSetChangesAndReportsWhatTheMachineSays(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	b := &box{value: 20.0}
	e := running(t, store, b.level(false))
	var last atomic.Value
	stop, err := e.Watch([]string{"a.level"}, func(r Reading) { last.Store(r) })
	if err != nil {
		t.Fatal(err)
	}
	defer stop()
	if err := e.Set("a.level", 41.0); err != nil {
		t.Fatal(err)
	}
	if got := last.Load().(Reading); got.Values[""] != 40.0 || got.State != OK {
		t.Errorf("Set returned before the window heard: %+v", got)
	}
	if err := e.Set("a.level", 40.0); err != nil || b.wrote != 1 {
		t.Errorf("setting what it is already: %v, %d writes", err, b.wrote)
	}
	b.late = 60 * time.Millisecond
	if err := e.Set("a.level", 60.0); err != nil {
		t.Errorf("a slow machine: %v", err)
	}
	b.late, b.stuck = 0, true
	wants(t, e.Set("a.level", 80.0), "the change had no effect")

	h := e.host(time.Now())
	log, err := h.Log()
	if err != nil || len(log) != 2 {
		t.Fatalf("%v %v", log, err)
	}
	if log[0]["was"] != "40" || log[0]["now"] != "60" || log[0]["name"] != "a.level" {
		t.Errorf("the latest change is %v", log[0])
	}
	// Even a long log knows what a setting was at first.
	for i := range logLimit + 10 {
		store.note("b", i, i+1)
	}
	changed, err := store.Changed()
	if want := []Changed{{Name: "a.level", Was: "20", Now: "60"}, {Name: "b", Was: "0", Now: "510"}}; err != nil || !slices.Equal(changed, want) {
		t.Errorf("changed: %v %v", changed, err)
	}
}

// What somebody wrote themselves is offered only while it is in use. Undoing a change has to bring it back.
func TestWhatWasWrittenByHandComesBack(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	var mu sync.Mutex
	at := "mine"
	choice := func(name string, others bool) Choice {
		return Choice{
			Name: name, On: Every(time.Hour), Keep: NoHistory, Others: others,
			Find: func(*Host) ([]Option, error) {
				mu.Lock()
				defer mu.Unlock()
				all := []Option{{Value: "a"}, {Value: "b"}}
				if at == "mine" {
					all = append(all, Option{Value: at})
				}
				return all, nil
			},
			Read:  func(*Host) (string, error) { mu.Lock(); defer mu.Unlock(); return at, nil },
			Write: func(_ *Host, to string) error { mu.Lock(); defer mu.Unlock(); at = to; return nil },
		}
	}
	e := running(t, store, choice("a.format", true), choice("a.device", false))
	for _, name := range []string{"a.format", "a.device"} {
		if err := e.Set(name, "a"); err != nil {
			t.Fatal(err)
		}
		if name == "a.device" {
			wants(t, e.Set(name, "mine"), "mine is no longer available")
		} else if err := e.Set(name, "mine"); err != nil {
			t.Error(err)
		}
	}
	wants(t, e.Set("a.format", "another"), "another is not one of the choices")
}

// What a headset is called can't be asked once it is unplugged. The log knows it from when it was chosen.
func TestTheLogKeepsWhatWasChosenByName(t *testing.T) {
	dir := t.TempDir()
	store, err := OpenStore(dir, nil)
	if err != nil {
		t.Fatal(err)
	}
	// As it is after an update: there are changes, but the names were never noted.
	store.note("a.output", "gone", "usb-1")
	if _, err := store.db.Exec(`drop table names`); err != nil {
		t.Fatal(err)
	}
	if err := store.Close(); err != nil {
		t.Fatal(err)
	}
	if store, err = OpenStore(dir, nil); err != nil {
		t.Fatal(err)
	}
	var mu sync.Mutex
	at := "usb-1"
	all := []Option{{Value: "usb-1", Label: "Headset"}, {Value: "pci-2", Label: "Speakers"}, {Value: "hdmi", Label: "Display"}, {Value: "same", Label: "same"}}
	e := running(t, store, Choice{
		Name: "a.output", On: Every(time.Hour), Keep: NoHistory,
		Find:  func(*Host) ([]Option, error) { mu.Lock(); defer mu.Unlock(); return slices.Clone(all), nil },
		Read:  func(*Host) (string, error) { mu.Lock(); defer mu.Unlock(); return at, nil },
		Write: func(_ *Host, to string) error { mu.Lock(); defer mu.Unlock(); at = to; return nil },
	})
	for _, to := range []string{"pci-2", "same"} {
		if err := e.Set("a.output", to); err != nil {
			t.Fatal(err)
		}
	}
	mu.Lock()
	all = all[1:]
	mu.Unlock()
	log, err := e.host(time.Now()).Log()
	if err != nil || len(log) != 3 {
		t.Fatalf("%v %v", log, err)
	}
	var got [][2]any
	for _, row := range log {
		got = append(got, [2]any{row["was_called"], row["now_called"]})
	}
	if want := [][2]any{{"Speakers", nil}, {"Headset", "Speakers"}, {nil, "Headset"}}; !slices.Equal(got, want) {
		t.Errorf("called %v, want %v", got, want)
	}
	wants(t, e.Set("a.output", "usb-1"), "Headset is no longer available")
	if changed, err := store.Changed(); err != nil || !slices.Equal(changed, []Changed{{Name: "a.output", Was: "gone", Now: "same"}}) {
		t.Errorf("changed: %v %v", changed, err)
	}
	// Only what is in the log is kept.
	var kept int
	if err := store.db.QueryRow(`select count(*) from names`).Scan(&kept); err != nil || kept != 2 {
		t.Errorf("%d names are kept, %v", kept, err)
	}
}

// A lamp with three steps takes the nearest. That is a change, and it isn't what was asked for.
func TestSetTellsAnotherValueFromNone(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	b := &box{value: 0.0}
	lamp := b.level(false).(Level)
	lamp.Write = func(_ *Host, v float64) error { return b.set(50 * math.Round(v/50)) }
	e := running(t, store, lamp)
	wants(t, e.Set("a.level", 60.0), "changed to a different value")
	wants(t, e.Set("a.level", 65.0), "the change had no effect")
	if changed, err := store.Changed(); err != nil || !slices.Equal(changed, []Changed{{Name: "a.level", Was: "0", Now: "50"}}) {
		t.Errorf("changed: %v %v", changed, err)
	}
}

func TestSetRefusesWhatDoesNotFit(t *testing.T) {
	b := &box{value: 20.0}
	fixed := Toggle{Name: "a.fixed", On: Every(time.Hour), Read: func(*Host) (bool, error) { return true, nil }, Keep: NoHistory}
	theme := Choice{
		Name: "a.theme", On: Every(time.Hour), Keep: NoHistory,
		Find: func(*Host) ([]Option, error) {
			return []Option{{Value: "x", Label: "X"}, {Value: "y", Label: "Y"}}, nil
		},
		Read:  func(*Host) (string, error) { return "x", nil },
		Write: func(*Host, string) error { return errors.New("no paint") },
	}
	host := Text{
		Name: "a.host", On: Every(time.Hour), Keep: NoHistory,
		Read:  func(*Host) (string, error) { return "x", nil },
		Check: func(s string) error { return errors.New("bad name") },
		Write: func(*Host, string) error { panic("must not run") },
	}
	crash := Toggle{
		Name: "a.crash", On: Every(time.Hour), Keep: NoHistory,
		Read: func(*Host) (bool, error) { return false, nil }, Write: func(*Host, bool) error { panic("boom") },
	}
	e := running(t, nil, b.level(false), fixed, theme, host, crash)
	for _, c := range []struct {
		name  string
		value any
		want  string
	}{
		{"a.none", true, "unknown metric"}, {"a.fixed", false, "can't be changed"}, {"a.level", "5", "not a finite number"},
		{"a.level", 101.0, "must be from"}, {"a.theme", "z", "z is not one of the choices"}, {"a.theme", "y", "no paint"},
		{"a.host", "y", "bad name"}, {"a.host", "a\nb", "single line"}, {"a.crash", true, "crashed: boom"},
	} {
		wants(t, e.Set(c.name, c.value), c.want)
	}
	if b.wrote != 0 {
		t.Errorf("%d writes got through", b.wrote)
	}
}

func TestATrialEndsWhereItBeganUnlessItIsKept(t *testing.T) {
	b := &box{value: 20.0}
	e := running(t, nil, b.level(true))
	set := func(v float64) {
		t.Helper()
		if err := e.Set("a.level", v); err != nil {
			t.Fatal(err)
		}
	}
	set(40)
	set(60) // the second one must not make 40 the way back
	if rows, _ := e.host(time.Now()).Trials(); len(rows) != 1 || rows[0]["name"] != "a.level" {
		t.Errorf("on trial: %v", rows)
	}
	eventually(t, "taken back", func() bool { return b.get() == 20.0 })
	wants(t, e.Keep("a.level"), "already kept or undone")

	set(40)
	if err := e.Keep("a.level"); err != nil {
		t.Fatal(err)
	}
	time.Sleep(2 * e.trialFor)
	if b.get() != 40.0 {
		t.Errorf("a kept change became %v", b.get())
	}
	set(60)
	if err := e.Undo("a.level"); err != nil || b.get() != 40.0 {
		t.Errorf("undo: %v, %v", err, b.get())
	}

	// Whoever sets it back has answered. It stays, and nothing is asked.
	set(60)
	set(80)
	set(40)
	if rows, _ := e.host(time.Now()).Trials(); len(rows) != 0 {
		t.Errorf("still on trial: %v", rows)
	}
	time.Sleep(2 * e.trialFor)
	if b.get() != 40.0 {
		t.Errorf("what was set back became %v", b.get())
	}
}

func TestATrialIsTakenBackWhenAtmosdEnds(t *testing.T) {
	b := &box{value: 20.0}
	e := NewEngine([]Metric{b.level(true).metric()}, t.TempDir(), nil)
	if err := e.Set("a.level", 40.0); err != nil {
		t.Fatal(err)
	}
	e.EndTrials()
	if b.get() != 20.0 {
		t.Errorf("left at %v", b.get())
	}
}

// A reading that began before a change must not put the old value back in the window.
func TestAReadingFromBeforeAChangeIsDropped(t *testing.T) {
	var value atomic.Bool
	reads := make(chan chan struct{}, 1)
	slow := Toggle{
		Name: "a.slow", On: Every(time.Hour), Keep: NoHistory,
		Read: func(*Host) (bool, error) {
			v := value.Load()
			select {
			case release := <-reads:
				<-release
			default:
			}
			return v, nil
		},
		Write: func(_ *Host, on bool) error { value.Store(on); return nil },
	}
	release := make(chan struct{})
	reads <- release
	e := running(t, nil, slow)
	var mu sync.Mutex
	var seen []any
	stop, err := e.Watch([]string{"a.slow"}, func(r Reading) {
		if r.State == OK {
			mu.Lock()
			seen = append(seen, r.Values[""])
			mu.Unlock()
		}
	})
	if err != nil {
		t.Fatal(err)
	}
	defer stop()
	eventually(t, "the slow reading began", func() bool { return len(reads) == 0 })
	if err := e.Set("a.slow", true); err != nil {
		t.Fatal(err)
	}
	close(release)
	count := func() int { mu.Lock(); defer mu.Unlock(); return len(seen) }
	eventually(t, "read again", func() bool { return count() >= 2 })
	mu.Lock()
	defer mu.Unlock()
	for _, v := range seen {
		if v != true {
			t.Fatalf("the window saw %v", seen)
		}
	}
}

// What turns something on and what turns it off wait for each other, and nothing else waits for them.
func TestActionsOfOneQueueWait(t *testing.T) {
	defer func() { actions = map[string]Action{} }()
	actions = map[string]Action{}
	began, end := make(chan string, 3), make(chan struct{})
	for name, queue := range map[string]string{"a.on": "a", "a.off": "a", "a.other": ""} {
		Offer(Action{Name: name, Queue: queue, Run: func(*Host, Args) (string, error) {
			began <- name
			<-end
			return "", nil
		}})
	}
	e := running(t, nil)
	var all sync.WaitGroup
	do := func(name string) { all.Go(func() { _, _ = e.Do(name, nil) }) }
	do("a.on")
	if got := <-began; got != "a.on" {
		t.Fatal(got)
	}
	do("a.off")
	do("a.other")
	if got := <-began; got != "a.other" {
		t.Errorf("%s began first", got)
	}
	select {
	case got := <-began:
		t.Errorf("%s didn't wait", got)
	case <-time.After(50 * time.Millisecond):
	}
	close(end)
	all.Wait()
	if got := <-began; got != "a.off" {
		t.Error(got)
	}
}

func TestActions(t *testing.T) {
	defer func() { actions = map[string]Action{} }()
	actions = map[string]Action{}
	var got Args
	state := "small"
	Offer(Action{
		Name: "a.greet", Takes: []Column{TextColumn("who"), NumberColumn("times", Count).Optional()},
		Run: func(_ *Host, a Args) (string, error) { got = a; return "hello " + a.Text("who"), nil },
	})
	Offer(Action{
		Name: "a.resize",
		Logs: func(*Host, Args) string { return state + " → big" },
		Undo: func(*Host, Args) (func(*Host) error, error) {
			was := state
			return func(*Host) error { state = was; return nil }, nil
		},
		Run: func(*Host, Args) (string, error) { state = "big"; return "", nil },
	})
	Offer(Action{
		Name: "a.fail",
		Logs: func(*Host, Args) string { return "nothing" },
		Run:  func(*Host, Args) (string, error) { return "", errors.New("no") },
	})
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	e := running(t, store)
	if said, err := e.Do("a.greet", map[string]any{"who": "Ada"}); err != nil || said != "hello Ada" || got.Number("times") != 0 {
		t.Errorf("%q %v %v", said, err, got)
	}
	for given, want := range map[string]map[string]any{
		"needs who": {}, "not text": {"who": 1.0}, "takes no x": {"who": "a", "x": true},
	} {
		_, err := e.Do("a.greet", want)
		wants(t, err, given)
	}
	if _, err := e.Do("a.resize", nil); err != nil || state != "big" {
		t.Fatal(state, err)
	}
	if err := e.Undo("a.resize"); err != nil || state != "small" {
		t.Error(state, err)
	}
	_, err = e.Do("a.fail", nil)
	wants(t, err, "no")
	// What was done and what was taken back, but not what failed or changes nothing.
	log, err := e.host(time.Now()).Log()
	if err != nil || len(log) != 2 || log[0]["now"] != "Taken back" || log[1]["now"] != "small → big" || log[1]["was"] != nil {
		t.Errorf("%v %v", log, err)
	}
	// None has a value from before, so `atmos reset` leaves them alone.
	if changed, err := store.Changed(); err != nil || len(changed) != 0 {
		t.Errorf("%v %v", changed, err)
	}
}

func TestEditKeepsLinksAndPermissions(t *testing.T) {
	root := t.TempDir()
	h := NewHost(root, time.Now())
	path := h.Home("conf/a.lua")
	edit := func(to string) {
		t.Helper()
		if err := h.Edit(path, func(string) (string, error) { return to, nil }); err != nil {
			t.Fatal(err)
		}
	}
	edit("one\n")
	real := h.Path(path)
	kept := filepath.Join(root, "kept.lua")
	for _, err := range []error{os.Chmod(real, 0o600), os.Rename(real, kept), os.Symlink(kept, real)} {
		if err != nil {
			t.Fatal(err)
		}
	}
	edit("two\n")
	data, _ := os.ReadFile(kept)
	info, _ := os.Stat(kept)
	link, _ := os.Lstat(real)
	if string(data) != "two\n" || info.Mode().Perm() != 0o600 || link.Mode()&os.ModeSymlink == 0 {
		t.Errorf("%q %v %v", data, info.Mode(), link.Mode())
	}
	if err := h.Edit(path, func(string) (string, error) { return "x", errors.New("no") }); err == nil {
		t.Error("a failed edit was reported as done")
	}
	if data, _ := os.ReadFile(kept); string(data) != "two\n" {
		t.Errorf("a failed edit left %q", data)
	}
	left, _ := filepath.Glob(filepath.Dir(real) + "/.*")
	if len(left) > 0 {
		t.Errorf("left behind: %v", left)
	}
}

func TestATestRootIsNeverLeft(t *testing.T) {
	root := t.TempDir()
	effect := filepath.Join(root, "effects", "admin turn it on", "etc", "it")
	if err := replace(effect, []byte("on")); err != nil {
		t.Fatal(err)
	}
	h := NewHost(root, time.Now())
	if err := errors.Join(h.Run("rm", "-rf", "x"), h.Admin("turn", "it", "on")); err != nil {
		t.Fatal(err)
	}
	if got := h.Did(); !reflect.DeepEqual(got, []string{"rm -rf x", "admin turn it on"}) {
		t.Errorf("did %q", got)
	}
	if text, err := h.Text("/etc/it"); text != "on" || err != nil {
		t.Errorf("%q %v", text, err)
	}
}

func TestComplaint(t *testing.T) {
	for printed, want := range map[string]string{
		"":                                  "",
		" \n\x1b[0m\n":                      "",
		"first\n\x1b[31;1mno sink\x1b[0m\n": "tool: no sink",
		"tool: no sink":                     "tool: no sink",
		"Error: Connection activation failed: Secrets were required.\n":                                                                  "Connection activation failed: Secrets were required.",
		"tool: Error: Connection activation failed: No valid secrets\nHint: use 'journalctl -xe NM_DEVICE=wlan0' to get more details.\n": "Connection activation failed: No valid secrets",
		"Hint: use another": "Hint: use another",
		"Job for a.service failed because the control process exited with error code.\nSee \"systemctl --user status a.service\" and \"journalctl --user -xeu a.service\" for details.\n": "Job for a.service failed because the control process exited with error code.",
		"A dependency job for a.service failed. See 'journalctl -xe' for details.\n":                                                                                                      "A dependency job for a.service failed.",
		"error: nothing to do": "tool: nothing to do",
		"Error:":               "tool: Error:",
		"\x1b]0;a title\x07Could not read the volume.\n\n": "Could not read the volume.",
		"10%\r50%\rdisk is full":                           "tool: disk is full",
		"Ångstrøm er ikke her":                             "Ångstrøm er ikke her",
		"Failed":                                           "tool: Failed",
	} {
		if got := complaint("tool", printed); got != want {
			t.Errorf("%q is told as %q, not %q", printed, got, want)
		}
	}
}

func TestRunSaysWhyItFailed(t *testing.T) {
	_, err := (&Host{}).run(Do{Name: "sh", Args: []string{"-c", "echo first >&2; echo the reason >&2; exit 3"}, Within: time.Second})
	wants(t, err, "sh: the reason")
	_, err = (&Host{}).run(Do{Name: "sh", Args: []string{"-c", "sleep 5"}, Within: 50 * time.Millisecond})
	wants(t, err, "did not answer")
	_, err = (&Host{}).run(Do{Name: "sh", Args: []string{"-c", "exit 3"}, Within: time.Second})
	wants(t, err, "sh failed without giving a reason (exit status 3)")
	_, err = (&Host{}).run(Do{Name: "no-such-program", Within: time.Second})
	wants(t, err, "not installed")
	out, err := (&Host{}).run(Do{Name: "cat", Input: "secret", Within: time.Second})
	if out != "secret" || err != nil {
		t.Errorf("%q %v", out, err)
	}
}

// A change to one of several things must not be left when another was changed just before.
func TestEachIsOnTrialByItself(t *testing.T) {
	defer func() { actions = map[string]Action{} }()
	actions = map[string]Action{}
	var mu sync.Mutex
	scale := map[string]string{"A": "1", "B": "1"}
	get := func(of string) string { mu.Lock(); defer mu.Unlock(); return scale[of] }
	set := func(of, to string) { mu.Lock(); defer mu.Unlock(); scale[of] = to }
	Offer(Action{
		Name: "a.scale", Takes: []Column{TextColumn("display"), TextColumn("scale")}, Each: "display",
		Logs: func(_ *Host, a Args) string {
			return a.Text("display") + ": " + get(a.Text("display")) + " → " + a.Text("scale")
		},
		Undo: func(_ *Host, a Args) (func(*Host) error, error) {
			was := get(a.Text("display"))
			return func(*Host) error { set(a.Text("display"), was); return nil }, nil
		},
		Run: func(_ *Host, a Args) (string, error) { set(a.Text("display"), a.Text("scale")); return "", nil },
	})
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	e := running(t, store)
	e.trialFor = time.Minute
	do := func(of, to string) {
		t.Helper()
		if _, err := e.Do("a.scale", map[string]any{"display": of, "scale": to}); err != nil {
			t.Fatal(err)
		}
	}
	do("A", "2")
	do("B", "2")
	do("B", "3")
	rows, _ := e.host(time.Now()).Trials()
	var said []string
	for _, row := range rows {
		said = append(said, fmt.Sprint(row["name"], " | ", row["change"]))
	}
	// What is taken back is what was there at first.
	if want := []string{"a.scale A | A: 1 → 2", "a.scale B | B: 1 → 3"}; !slices.Equal(said, want) {
		t.Errorf("%q, not %q", said, want)
	}
	if err := e.Keep("a.scale A"); err != nil {
		t.Error(err)
	}
	if err := e.Undo("a.scale B"); err != nil || get("A") != "2" || get("B") != "1" {
		t.Error(get("A"), get("B"), err)
	}
	log, err := e.host(time.Now()).Log()
	if err != nil || log[0]["now"] != "B: taken back" {
		t.Errorf("%v %v", log, err)
	}
	// What each was at first, and is now, also after many more changes.
	for i := range logLimit + 10 {
		store.note("a.scale", nil, fmt.Sprintf("C: %d → %d", i, i+1))
	}
	changed, err := store.Changed()
	want := []Changed{{"a.scale", "A", "1", "2", "", ""}, {"a.scale", "C", "0", "510", "", ""}}
	if err != nil || !slices.Equal(slices.DeleteFunc(changed, func(c Changed) bool { return c.Of == "B" }), want) {
		t.Errorf("changed: %v %v", changed, err)
	}
	// By itself, too.
	e.trialFor = 50 * time.Millisecond
	do("A", "3")
	do("B", "3")
	for range 100 {
		if get("A") == "2" && get("B") == "1" {
			return
		}
		time.Sleep(20 * time.Millisecond)
	}
	t.Error("left as they were:", get("A"), get("B"))
}

func TestCodeTellsWhatWasCalledOff(t *testing.T) {
	for want, err := range map[string]error{
		"dismissed": fmt.Errorf("sh: %w", Dismissed), "denied": NotAllowed, "failed": errors.New("no"),
	} {
		if got := Code(err); got != want {
			t.Errorf("%v is %q, not %q", err, got, want)
		}
	}
}
