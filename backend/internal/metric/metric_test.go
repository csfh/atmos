package metric

import (
	"context"
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

func one(v float64) Reader { return One(func(*Host) (float64, error) { return v, nil }) }

func TestCheckRefusesBadDefinitions(t *testing.T) {
	yes := func(*Host) (bool, error) { return true, nil }
	name := func(*Host) (string, error) { return "a", nil }
	rows := func(*Host) ([]Row, error) { return nil, nil }
	often := Every(time.Second)
	good := Timeseries{Name: "a.b", Unit: Count, Every: time.Second, Read: one(1), Keep: LatestOnly()}
	table := Table{Name: "a.b", Columns: []Column{TextColumn("id"), FlagColumn("on"), ListColumn("in"), OptionsColumn("options")}, Key: "id", On: often, Read: rows}
	for _, d := range []Definition{
		good, table, Fact{Name: "a.b", Read: name}, Toggle{Name: "a.b", On: Service("x.y"), Read: yes, Keep: NoHistory},
		Choice{Name: "a.b", Options: []string{"a", "b"}, On: often, Read: name, Keep: NoHistory},
		Choice{Name: "a.b", Find: func(*Host) ([]Option, error) { return nil, nil }, On: often, Read: name, Keep: NoHistory},
		Level{Name: "a.b", Unit: Percent, Max: 1, On: often, Read: func(*Host) (float64, error) { return 0, nil }, Keep: NoHistory},
		Text{Name: "a.b", On: often, Read: name, Keep: NoHistory},
	} {
		if err := validate(d.metric()); err != nil {
			t.Error(err)
		}
	}
	but := func(change func(*Timeseries)) Definition { d := good; change(&d); return d }
	columns := func(key string, c ...Column) Definition { d := table; d.Key, d.Columns = key, c; return d }
	shared := Share(func(*Host) (map[string]Counter, error) { return nil, nil })
	rated := Rate(func(*Host) (map[string]float64, error) { return nil, nil })
	hour := time.Hour
	for _, c := range []struct {
		want string
		d    Definition
	}{
		{"lower-case words", but(func(d *Timeseries) { d.Name = "CPU" })},
		{"no unit", but(func(d *Timeseries) { d.Unit = Unit{} })},
		{"no interval", but(func(d *Timeseries) { d.Every = 0 })},
		{"no callback", but(func(d *Timeseries) { d.Read = Reader{} })},
		{"no pruning", but(func(d *Timeseries) { d.Keep = Keep{} })},
		{"but only reads", but(func(d *Timeseries) { d.Keep = Record(time.Millisecond, hour) })},
		{"at least one", but(func(d *Timeseries) { d.Keep = Record(hour, time.Second) })},
		{"no longer than", but(func(d *Timeseries) { d.Keep = Record(time.Minute, hour).ThenAverage(time.Second, 2*hour) })},
		{"expire before", but(func(d *Timeseries) { d.Keep = Record(time.Second, hour).ThenAverage(time.Minute, time.Minute) })},
		{"Share gives", but(func(d *Timeseries) { d.Read = shared })},
		{"Rate gives", but(func(d *Timeseries) { d.Read = rated })},
		{"no callback", Toggle{Name: "a.b", On: often, Keep: NoHistory}},
		{"nothing says when", Toggle{Name: "a.b", Read: yes, Keep: 1}},
		{"no service", Toggle{Name: "a.b", On: Service(""), Read: yes, Keep: 1}},
		{"no pruning", Toggle{Name: "a.b", On: often, Read: yes}},
		{"all day", Toggle{Name: "a.b", On: often, Read: yes, Keep: 1}},
		{"different options", Choice{Name: "a.b", Options: []string{"a", "a"}, On: often, Read: name, Keep: NoHistory}},
		{"above Min", Level{Name: "a.b", Unit: Percent, On: often, Read: func(*Host) (float64, error) { return 0, nil }, Keep: NoHistory}},
		{"no callback", Fact{Name: "a.b"}},
		{"no callback", Table{Name: "a.b", On: often}},
		{"same name", columns("id", TextColumn("id"), TextColumn("id"))},
		{"Key must", columns("nope", TextColumn("id"))},
		{"Key must", columns("id", TextColumn("id").Optional())},
		{"Key must", columns("on", FlagColumn("on"))},
		{"Key must", columns("in", ListColumn("in"))},
		{"a column is", columns("id", TextColumn("id"), TextColumn("Bad Name"))},
	} {
		if err := validate(c.d.metric()); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Errorf("want an error with %q, got %v", c.want, err)
		}
	}
}

// What a callback returns must be what the definition says.
func TestVerify(t *testing.T) {
	choice := Metric{Kind: KindChoice, Options: []string{"a", "b"}}
	others := Metric{Kind: KindChoice, Options: []string{"a", "b"}, Others: true}
	table := Metric{Kind: KindTable, Key: "id", Columns: []Column{TextColumn("id"), NumberColumn("n", Count).Optional()}}
	value := func(v any) sample { return sample{values: Values{"": v}} }
	for _, c := range []struct {
		m    Metric
		s    sample
		good bool
	}{
		{Metric{Kind: KindToggle}, value(true), true},
		{Metric{Kind: KindToggle}, value(1.0), false},
		{Metric{Kind: KindLevel}, value(math.Inf(1)), false},
		{choice, value("b"), true},
		{choice, value("c"), false},
		{others, value("c"), true},
		{others, value(""), false},
		{others, value("Usage: choose a or b"), false},
		{table, sample{rows: []Row{{"id": "x", "n": 1.0}, {"id": "y"}}}, true},
		{table, sample{rows: []Row{{"n": 1.0}}}, false},
		{table, sample{rows: []Row{{"id": "x"}, {"id": "x"}}}, false},
		{table, sample{rows: []Row{{"id": "x", "n": "1"}}}, false},
		{table, sample{rows: []Row{{"id": "x", "extra": true}}}, false},
	} {
		if err := c.m.verify(c.s); (err == nil) != c.good {
			t.Errorf("%s %v gave %v", c.m.Kind, c.s, err)
		}
	}
}

func TestShareAndRate(t *testing.T) {
	counters := []map[string]Counter{
		{"a": {10, 100}, "b": {50, 100}},
		{"a": {35, 200}, "b": {40, 200}, "new": {1, 2}},
		{"a": {35, 200}, "b": {40, 200}},
	}
	i := -1
	r := Share(func(*Host) (map[string]Counter, error) { i++; return counters[i], nil }).start()
	if _, err := r(NewHost("", time.Now())); !errors.Is(err, errPending) {
		t.Fatalf("the first sample gave %v", err)
	}
	got, err := r(NewHost("", time.Now()))
	// b went backwards, as idle time can: 0, not a negative share.
	if err != nil || len(got.values) != 2 || got.values["a"] != 25.0 || got.values["b"] != 0.0 {
		t.Fatalf("got %v, %v", got, err)
	}
	if got, err := r(NewHost("", time.Now())); err == nil {
		t.Fatalf("counters that stood still gave %v", got)
	}

	bytes := []map[string]float64{{"x": 1000, "reset": 900}, {"x": 5000, "reset": 3, "new": 7}}
	i = -1
	start := time.Now()
	r = Rate(func(*Host) (map[string]float64, error) { i++; return bytes[i], nil }).start()
	_, _ = r(NewHost("", start))
	got, err = r(NewHost("", start.Add(2*time.Second)))
	if err != nil || len(got.values) != 1 || got.values["x"] != 2000.0 {
		t.Fatalf("got %v, %v", got, err)
	}
}

func TestAfterNeverInventsAValue(t *testing.T) {
	at := time.UnixMilli(5000)
	pending := Reading{Name: "a.b", State: Pending}
	for want, err := range map[State]error{
		Unavailable: &fs.PathError{Err: fs.ErrNotExist}, Denied: &fs.PathError{Err: fs.ErrPermission}, Failed: errors.New("odd"),
	} {
		if r := after(pending, at, outcome{err: err}); r.State != want || r.Values != nil || r.Reason == "" || r.At != 0 {
			t.Errorf("%v gave %+v", err, r)
		}
	}
	good := after(pending, at, outcome{sample: sample{values: Values{"": 4.0}}})
	if r := after(pending, at, outcome{err: Absent("none here")}); r.State != Unavailable || r.Reason != "none here" {
		t.Errorf("absent gave %+v", r)
	}
	r := after(good, at.Add(time.Second), outcome{err: errors.New("odd")})
	if r.State != Stale || r.Values[""] != 4.0 || r.At != 5000 || r.Reason != "odd" {
		t.Errorf("a failure after a value gave %+v", r)
	}
	if r := after(r, at.Add(2*time.Second), outcome{sample: sample{values: Values{"": 5.0}}}); r.State != OK || r.Reason != "" {
		t.Errorf("recovering gave %+v", r)
	}
}

func TestAFileIsReadOncePerRound(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "f")
	write := func(s string) {
		if err := os.WriteFile(path, []byte(s), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	write("1")
	h := NewHost(dir, time.Now())
	first, _ := h.File("/f")
	write("2")
	again, _ := h.File("/f")
	next, _ := NewHost(dir, time.Now()).File("/f")
	if string(first)+string(again)+string(next) != "112" {
		t.Fatalf("got %s %s %s", first, again, next)
	}
}

func engine(t *testing.T, timeout time.Duration, all ...Metric) *Engine {
	e := NewEngine(all, "", nil)
	e.timeout = timeout
	ctx, stop := context.WithCancel(context.Background())
	t.Cleanup(stop)
	go e.Run(ctx)
	return e
}

// until waits for a reading in the wanted state.
func until(t *testing.T, readings chan Reading, want State) Reading {
	t.Helper()
	deadline := time.After(5 * time.Second)
	for {
		select {
		case r := <-readings:
			if r.State == want {
				return r
			}
		case <-deadline:
			t.Fatalf("no %s reading", want)
		}
	}
}

func TestAProgramThatReadsAFileIsAskedOnceForEachOfItsContents(t *testing.T) {
	dir := t.TempDir()
	file, runs := filepath.Join(dir, "settings"), filepath.Join(dir, "runs")
	write := func(words string) {
		// As dconf does it, in place of the last one.
		if err := os.WriteFile(file+".new", []byte(words), 0o600); err != nil {
			t.Fatal(err)
		}
		if err := os.Rename(file+".new", file); err != nil {
			t.Fatal(err)
		}
	}
	e, now := NewEngine(nil, "", nil), time.Now()
	asked := func(after time.Duration, want string, times int) {
		t.Helper()
		got, err := e.host(now.Add(after)).CommandOf(file, "sh", "-c", `echo >> "$1"; cat "$0"`, file, runs)
		if err != nil || got != want {
			t.Fatalf("got %q, %v, not %q", got, err, want)
		}
		if n, _ := os.ReadFile(runs); len(n) != times {
			t.Fatalf("it ran %d times, not %d", len(n), times)
		}
	}
	write("one")
	asked(0, "one", 1)
	asked(2*time.Second, "one", 1)
	write("two") // as long as the last
	asked(4*time.Second, "two", 2)
	asked(6*time.Second, "two", 2)
	asked(2*time.Minute, "two", 3)
	// Whoever changes something, or looks again, is told what is so.
	if err := e.host(now).Run("true"); err != nil {
		t.Fatal(err)
	}
	asked(2*time.Minute, "two", 4)
	e.Refresh()
	asked(2*time.Minute, "two", 5)
	// With no file to go by, it is asked every time.
	for want := range 2 {
		if _, err := e.host(now).CommandOf(file+" of nobody", "sh", "-c", `echo >> "$0"`, runs); err != nil {
			t.Fatal(err)
		}
		if n, _ := os.ReadFile(runs); len(n) != 6+want {
			t.Fatalf("it ran %d times, not %d", len(n), 6+want)
		}
	}
}

func TestANoIsKeptAsLongAsAYes(t *testing.T) {
	dir := t.TempDir()
	rules, runs := filepath.Join(dir, "rules"), filepath.Join(dir, "runs")
	if err := os.Mkdir(rules, 0o700); err != nil {
		t.Fatal(err)
	}
	e, now := NewEngine(nil, "", nil), time.Now()
	asked := func(after time.Duration, script string, want bool, times int) {
		t.Helper()
		h := e.host(now.Add(after))
		if got := h.AgreesWhile(h.SignOf(filepath.Join(dir, "nothing"), rules), "sh", "-c", `echo >> "$1"; `+script, rules, runs); got != want {
			t.Fatalf("got %v, not %v", got, want)
		}
		if n, _ := os.ReadFile(runs); len(n) != times {
			t.Fatalf("it ran %d times, not %d", len(n), times)
		}
	}
	const rule = `[ -e "$0/rule" ]`
	asked(0, rule, false, 1)
	asked(2*time.Second, rule, false, 1)
	if err := os.WriteFile(filepath.Join(rules, "rule"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	asked(4*time.Second, rule, true, 2)
	asked(6*time.Second, rule, true, 2)
	if err := os.Remove(filepath.Join(rules, "rule")); err != nil {
		t.Fatal(err)
	}
	asked(8*time.Second, rule, false, 3)
	asked(2*time.Minute, rule, false, 4)
	// One that didn't get to answer is asked again.
	asked(0, "kill -9 $$", false, 5)
	asked(2*time.Second, "kill -9 $$", false, 6)
}

func TestReadsOnlyWhileWatchedAndStartsOver(t *testing.T) {
	var reads atomic.Int64
	m := Metric{Name: "a.b", Unit: Percent, When: Every(10 * time.Millisecond), Read: Share(func(*Host) (map[string]Counter, error) {
		n := float64(reads.Add(1))
		return map[string]Counter{"": {n, 2 * n}}, nil
	})}
	e := engine(t, time.Second, m)
	time.Sleep(50 * time.Millisecond)
	if n := reads.Load(); n != 0 {
		t.Fatalf("read %d times with nobody watching", n)
	}
	for range 2 {
		readings := make(chan Reading, 1000)
		cancel, err := e.Watch([]string{"a.b"}, func(r Reading) { readings <- r })
		if err != nil {
			t.Fatal(err)
		}
		if first := <-readings; first.State != Pending {
			t.Fatalf("watching began with %+v", first)
		}
		if r := until(t, readings, OK); r.Values[""] != 50.0 {
			t.Fatalf("got %+v", r)
		}
		cancel()
		time.Sleep(30 * time.Millisecond)
		n := reads.Load()
		time.Sleep(50 * time.Millisecond)
		if reads.Load() != n {
			t.Fatal("still reading after the last watcher left")
		}
	}
	if _, err := e.Watch([]string{"no.such"}, func(Reading) {}); err == nil {
		t.Fatal("watched an unknown metric")
	}
}

func TestRefreshReadsWhatIsOldAndCheap(t *testing.T) {
	reads := map[string]*atomic.Int64{}
	counted := func(name string, every time.Duration) Metric {
		n := &atomic.Int64{}
		reads[name] = n
		return Metric{Name: name, Kind: KindFact, Unit: Count, When: Every(every), Read: One(func(*Host) (float64, error) {
			return float64(n.Add(1)), nil
		})}
	}
	e := engine(t, time.Second, counted("a.slow", time.Minute), counted("a.costly", time.Hour))
	names := []string{"a.slow", "a.costly"}
	cancel, err := e.Watch(names, func(Reading) {})
	if err != nil {
		t.Fatal(err)
	}
	defer cancel()
	refreshed := func(slow int64) {
		t.Helper()
		time.Sleep(50 * time.Millisecond)
		e.Refresh()
		time.Sleep(50 * time.Millisecond)
		if s, c := reads["a.slow"].Load(), reads["a.costly"].Load(); s != slow || c != 1 {
			t.Fatalf("read %d and %d times, not %d and 1", s, c, slow)
		}
	}
	refreshed(1) // both were read just now
	e.mu.Lock()
	for _, name := range names {
		e.slots[name].began = time.Now().Add(-fresh)
	}
	e.mu.Unlock()
	refreshed(2)
	refreshed(2)
}

func TestAPathThatChangedIsReadOnceItRests(t *testing.T) {
	dir := t.TempDir()
	var reads atomic.Int64
	e := NewEngine([]Metric{{
		Name: "a.b", Unit: Count, When: Every(time.Hour), Follows: dir,
		Read: One(func(*Host) (float64, error) { return float64(reads.Add(1)), nil }),
	}}, "", nil)
	e.glance = 100 * time.Millisecond
	ctx := t.Context()
	go e.Run(ctx)
	cancel, err := e.Watch([]string{"a.b"}, func(Reading) {})
	if err != nil {
		t.Fatal(err)
	}
	defer cancel()
	time.Sleep(250 * time.Millisecond)
	if n := reads.Load(); n != 1 {
		t.Fatalf("read %d times with nothing changed", n)
	}
	for i := range 20 { // half a second without rest
		if err := os.Mkdir(filepath.Join(dir, strconv.Itoa(i)), 0o755); err != nil {
			t.Fatal(err)
		}
		time.Sleep(25 * time.Millisecond)
	}
	if n := reads.Load(); n != 1 {
		t.Fatalf("read %d times while it was changing", n)
	}
	time.Sleep(500 * time.Millisecond)
	if n := reads.Load(); n != 2 {
		t.Fatalf("read %d times, not once more at the end", n)
	}
}

func TestBadCallbacksAreReportedAndDoNotSpread(t *testing.T) {
	release := make(chan struct{})
	var once sync.Once
	defer once.Do(func() { close(release) })
	fast := func(name string, read func(*Host) (float64, error)) Metric {
		return Metric{Name: name, Unit: Count, When: Every(10 * time.Millisecond), Read: One(read)}
	}
	e := engine(t, 50*time.Millisecond,
		fast("it.crashes", func(*Host) (float64, error) { panic("boom") }),
		fast("it.nans", func(*Host) (float64, error) { return math.NaN(), nil }),
		fast("it.hangs", func(*Host) (float64, error) { <-release; return 1, nil }),
		fast("it.works", func(*Host) (float64, error) { return 1, nil }))
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	got, err := e.Get(ctx, []string{"it.crashes", "it.nans", "it.hangs", "it.works"})
	if err != nil {
		t.Fatal(err)
	}
	for i, want := range []string{"failed boom", "failed NaN", "failed no answer", "ok"} {
		state, reason, _ := strings.Cut(want, " ")
		if string(got[i].State) != state || !strings.Contains(got[i].Reason, reason) {
			t.Errorf("want %s, got %+v", want, got[i])
		}
	}
	// A callback that answers late is asked again.
	readings := make(chan Reading, 1000)
	stop, _ := e.Watch([]string{"it.hangs"}, func(r Reading) { readings <- r })
	defer stop()
	until(t, readings, Failed)
	once.Do(func() { close(release) })
	until(t, readings, OK)
}

func TestNextDueKeepsTheBeat(t *testing.T) {
	base := time.Unix(1000, 0)
	for offset, want := range map[time.Duration]time.Duration{0: time.Second, 200 * time.Millisecond: time.Second, 700 * time.Millisecond: 2 * time.Second} {
		if got := nextDue(base.Add(offset), time.Second); !got.Equal(base.Add(want)) {
			t.Errorf("at +%v the next is %v", offset, got.Sub(base))
		}
	}
}

func ExampleFingerprint() {
	a := []Metric{{Name: "a.b", Unit: Bytes, When: Every(time.Second)}}
	b := []Metric{{Name: "a.b", Unit: Count, When: Every(time.Second)}}
	fmt.Println(Fingerprint(a) == Fingerprint(slices.Clone(a)), Fingerprint(a) == Fingerprint(b))
	// Output: true false
}

// What goes wrong once and is soon read again is no problem yet. What waits longer for its clock, or
// goes wrong again, is.
func TestOneFailureIsNoProblemYet(t *testing.T) {
	often, rarely := Metric{Name: "a.often", When: Every(time.Second)}, Metric{Name: "a.rarely", When: Every(time.Hour)}
	slowly := Metric{Name: "a.slowly", When: Every(30 * time.Second)}
	signals := Metric{Name: "a.signals", When: Log}
	e := NewEngine([]Metric{often, rarely, signals, slowly}, "", nil)
	at := time.Now()
	round := func(err error) string {
		at = at.Add(time.Second)
		var told []string
		for _, s := range e.slots {
			e.finish(s, at, outcome{err: err}, true)
		}
		rows, _ := e.host(at).Unread()
		for _, row := range rows {
			told = append(told, row["name"].(string))
		}
		slices.Sort(told)
		return strings.Join(told, " ")
	}
	for _, m := range []Metric{often, rarely, signals, slowly} {
		w := &watcher{deliver: func(Reading) {}}
		e.slots[m.Name] = &slot{metric: m, watchers: map[*watcher]struct{}{w: {}}}
	}
	wrong := errors.New("no answer within 2s")
	for i, step := range []struct {
		err  error
		want string
	}{
		{nil, ""}, {wrong, "a.slowly"}, {nil, ""}, {wrong, "a.slowly"}, {wrong, "a.often a.rarely a.signals a.slowly"},
		{wrong, "a.often a.rarely a.signals a.slowly"}, {nil, ""}, {Absent("none"), ""}, {Absent("none"), ""},
		{wrong, "a.slowly"},
	} {
		if got := round(step.err); got != step.want {
			t.Errorf("step %d tells of %q, not %q", i, got, step.want)
		}
	}
}

// A list that is read once an hour isn't gone for an hour because the network was down for a moment. As long
// as it stays down, it is asked for less and less.
func TestWhatIsReadRarelyIsTriedAgainSoon(t *testing.T) {
	hourly := Metric{Name: "a.hourly", When: Every(time.Hour)}
	e, wrong := NewEngine([]Metric{hourly}, "", nil), errors.New("no answer")
	s := &slot{metric: hourly, watchers: map[*watcher]struct{}{}}
	for i, step := range []struct {
		err  error
		want time.Duration
	}{
		{wrong, 5 * time.Second}, {wrong, 15 * time.Second}, {wrong, 45 * time.Second}, {wrong, 135 * time.Second},
		{wrong, 5 * time.Minute}, {wrong, 5 * time.Minute}, {nil, time.Hour}, {wrong, 5 * time.Second},
		// What the machine doesn't have won't be there in a moment.
		{Absent("none"), time.Hour},
	} {
		now := time.Now()
		s.due = now.Add(time.Hour)
		e.finish(s, now, outcome{err: step.err}, true)
		if got := s.due.Sub(now); got < step.want || got > step.want+time.Second {
			t.Errorf("step %d is read again in %v, not %v", i, got, step.want)
		}
	}
	for _, beat := range []time.Duration{time.Second, 15 * time.Second} {
		if _, soon := again(beat, 1); soon {
			t.Errorf("what is read every %v has its clock", beat)
		}
	}
}

// A window gets lists as they are, so one that isn't there would be another thing than an empty one.
func TestAColumnHoldsWhatItSays(t *testing.T) {
	m := Table{
		Name: "a.b", Columns: []Column{TextColumn("id"), ListColumn("in").Optional(), OptionsColumn("options").Optional()}, Key: "id",
	}.metric()
	for _, c := range []struct {
		row  Row
		fits bool
	}{
		{Row{"id": "a"}, true},
		{Row{"id": "a", "in": []string{}, "options": []Option{}}, true},
		{Row{"id": "a", "in": []string{"b c"}, "options": []Option{{Value: "b", Label: "B"}}}, true},
		{Row{"id": "a", "in": []string(nil)}, false},
		{Row{"id": "a", "options": []Option(nil)}, false},
		{Row{"id": "a", "in": "b c"}, false},
		{Row{"id": "a", "options": []string{"b"}}, false},
		{Row{"id": []string{"a"}}, false},
	} {
		if err := m.verifyRows([]Row{c.row}); (err == nil) != c.fits {
			t.Errorf("%v: %v", c.row, err)
		}
	}
}

// What a client goes by where there is nothing is what is read then.
func TestATextSaysWhereThereIsNone(t *testing.T) {
	for reads, want := range map[string]string{"": "Empty", "3 GB": "3 GB"} {
		read := func(*Host) (string, error) { return reads, nil }
		for _, d := range []Definition{
			Fact{Name: "a.bin", Read: read, Without: "Empty"}, Text{Name: "a.bin", Read: read, Without: "Empty"},
			Text{Name: "a.bin", Read: read, Without: "Empty", Folder: true},
		} {
			m := New(d)
			if s, err := m.Read.start()(NewHost(t.TempDir(), time.Now())); err != nil || !maps.Equal(s.values, Values{"": want}) || m.Without != "Empty" {
				t.Errorf("%q: %v %v", reads, s.values, err)
			}
		}
	}
}

// A dialog for another folder starts from one that is there.
func TestAFolderThatIsGoneHasTheNearestOne(t *testing.T) {
	root := t.TempDir()
	if err := os.MkdirAll(root+"/data/film", 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(root+"/data/a file", nil, 0o644); err != nil {
		t.Fatal(err)
	}
	for says, want := range map[string]Values{
		"/data/film":       {"": "/data/film"},
		"/data/film/a/b":   {"": "/data/film/a/b", Nearest: "/data/film"},
		"/data/a file":     {"": "/data/a file", Nearest: "/data"},
		"/elsewhere/shots": {"": "/elsewhere/shots", Nearest: "/"},
		"":                 {"": ""},
		"shots":            {"": "shots"},
	} {
		m := New(Text{Name: "a.folder", Read: func(*Host) (string, error) { return says, nil }, Folder: true})
		if s, err := m.Read.start()(NewHost(root, time.Now())); err != nil || !maps.Equal(s.values, want) {
			t.Errorf("%q: %v %v", says, s.values, err)
		}
	}
}
