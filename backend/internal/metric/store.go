package metric

import (
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"time"

	_ "modernc.org/sqlite" // SQLite itself, compiled in
)

const schema = `
create table if not exists series(id integer primary key, name text not null, key text not null, unique(name, key));
create table if not exists raw(series int, at int, v real, primary key(series, at)) without rowid;
create table if not exists rolled(series int, at int, avg real, min real, max real, n int, primary key(series, at)) without rowid;
create table if not exists changes(series int, at int, v, primary key(series, at)) without rowid;
create table if not exists log(id integer primary key, at int, name text, was, now);
create table if not exists names(name text, value text, label text, primary key(name, value)) without rowid;
create table if not exists meta(key text primary key, value) without rowid;
pragma user_version = 1;`

// Store is the history: one SQLite file. Readings wait in memory until Flush, so a crash loses
// what came after the last one.
//
// The nil Store keeps nothing, and neither does an Unopened one.
type Store struct {
	metrics map[string]Metric
	// unopened is why there is no db.
	unopened error

	mu         sync.Mutex
	collecting bool
	// broken is why the history can't be written.
	broken error
	steps  map[series]*step
	last   map[series]any
	queue  []entry

	// writing orders everything that uses db.
	writing sync.Mutex
	db      *sql.DB
	ids     map[series]int64
}

type series struct{ name, key string }

// step averages the readings of a Timeseries that fall in one step of its history.
type step struct {
	at  int64
	sum float64
	n   int
}

type entry struct {
	series
	at     int64
	value  any
	change bool
}

// queueLimit is how many readings wait at most when the disk refuses them.
const queueLimit = 100_000

// Unopened stands in for a history that OpenStore couldn't open, so windows can be told why.
func Unopened(reason error) *Store { return &Store{unopened: reason} }

// missing is why there is no history to work with, or nil when there is one.
func (s *Store) missing() error {
	switch {
	case s == nil:
		return Absent("history isn't available")
	case s.unopened != nil:
		return fmt.Errorf("the history can't be opened: %w", s.unopened)
	}
	return nil
}

// OpenStore opens the history in dir, which only the user can read, and drops what belongs to
// metrics that no longer exist.
func OpenStore(dir string, all []Metric) (*Store, error) {
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return nil, err
	}
	path := filepath.Join(dir, "history.db")
	f, err := os.OpenFile(path, os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		return nil, err
	}
	f.Close()
	at := url.URL{Scheme: "file", Path: path, RawQuery: "_pragma=busy_timeout(2000)&_pragma=journal_mode(WAL)&_pragma=synchronous(NORMAL)"}
	db, err := sql.Open("sqlite", at.String())
	if err != nil {
		return nil, err
	}
	db.SetMaxOpenConns(1)
	s := &Store{
		metrics: map[string]Metric{}, collecting: true, steps: map[series]*step{}, last: map[series]any{},
		db: db, ids: map[series]int64{},
	}
	for _, m := range all {
		s.metrics[m.Name] = m
	}
	if err := s.load(); err != nil {
		db.Close()
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	return s, nil
}

func (s *Store) load() error {
	if _, err := s.db.Exec(schema); err != nil {
		return err
	}
	if err := s.addUndo(); err != nil {
		return err
	}
	err := s.db.QueryRow(`select value from meta where key = 'collecting'`).Scan(&s.collecting)
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		return err
	}
	// The last value of each, so a restart isn't recorded as a change.
	rows, err := s.db.Query(`select name, key, id, (select v from changes where series = id order by at desc limit 1) from series`)
	if err != nil {
		return err
	}
	defer rows.Close()
	var gone []any
	for rows.Next() {
		var at series
		var id int64
		var v any
		if err := rows.Scan(&at.name, &at.key, &id, &v); err != nil {
			return err
		}
		m, known := s.metrics[at.name]
		if !known || !m.Keep.recorded() {
			gone = append(gone, id)
			continue
		}
		s.ids[at] = id
		if v != nil {
			s.last[at] = m.stored(v)
		}
	}
	if err := errors.Join(rows.Err(), rows.Close()); err != nil {
		return err
	}
	for _, id := range gone {
		for _, q := range []string{
			`delete from raw where series = ?`, `delete from rolled where series = ?`,
			`delete from changes where series = ?`, `delete from series where id = ?`,
		} {
			if _, err := s.db.Exec(q, id); err != nil {
				return err
			}
		}
	}
	return nil
}

// stored gives a value from the database its type back: SQLite has no booleans.
func (m Metric) stored(v any) any {
	switch n := v.(type) {
	case int64:
		if m.holds() == flag {
			return n != 0
		}
		return float64(n)
	case []byte:
		return string(n)
	}
	return v
}

// Close saves what is waiting and closes the file.
func (s *Store) Close() error {
	if s.missing() != nil {
		return nil
	}
	s.mu.Lock()
	for at, step := range s.steps {
		s.finish(at, step)
	}
	s.steps = map[series]*step{}
	s.mu.Unlock()
	err := s.Flush()
	s.writing.Lock()
	defer s.writing.Unlock()
	return errors.Join(err, s.db.Close())
}

// Collecting is whether readings are added to the history.
func (s *Store) Collecting() (bool, error) {
	if err := s.missing(); err != nil {
		return false, err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.broken != nil {
		return false, fmt.Errorf("the history can't be saved: %w", s.broken)
	}
	return s.collecting, nil
}

func (s *Store) setCollecting(on bool) error {
	if err := s.missing(); err != nil {
		return err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	if _, err := s.db.Exec(`insert into meta values('collecting', ?) on conflict do update set value = excluded.value`, on); err != nil {
		return err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.collecting = on
	return nil
}

// add takes in a good reading, as far as the metric's pruning strategy wants it.
func (s *Store) add(m Metric, r Reading) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if !s.collecting {
		return
	}
	for key, v := range r.Values {
		at := series{m.Name, key}
		if m.Keep.changes > 0 {
			if old, known := s.last[at]; !known || old != v {
				s.last[at] = v
				s.enqueue(entry{at, r.At, v, true})
			}
			continue
		}
		long := m.Keep.step.Milliseconds()
		begins := r.At - r.At%long
		now := s.steps[at]
		if now == nil || now.at != begins {
			if now != nil {
				s.finish(at, now)
			}
			now = &step{at: begins}
			s.steps[at] = now
		}
		now.sum += v.(float64)
		now.n++
	}
}

func (s *Store) finish(at series, done *step) {
	s.enqueue(entry{at, done.at, done.sum / float64(done.n), false})
}

func (s *Store) enqueue(e entry) {
	if len(s.queue) >= queueLimit {
		s.queue = s.queue[1:]
	}
	s.queue = append(s.queue, e)
}

// Flush writes what is waiting to disk. After a failure it stays waiting.
func (s *Store) Flush() error {
	if s.missing() != nil {
		return nil
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	s.mu.Lock()
	queue := s.queue
	s.queue = nil
	s.mu.Unlock()
	if len(queue) == 0 {
		return nil
	}
	err := s.write(queue)
	s.mu.Lock()
	defer s.mu.Unlock()
	s.broken = err
	if err != nil {
		s.queue = append(queue, s.queue...)
		s.queue = s.queue[max(0, len(s.queue)-queueLimit):]
	}
	return err
}

func (s *Store) write(queue []entry) error {
	return s.transaction(func(tx *sql.Tx) error {
		fresh := map[series]int64{}
		for _, e := range queue {
			id, known := s.ids[e.series]
			if !known {
				id, known = fresh[e.series]
			}
			if !known {
				if err := tx.QueryRow(`insert into series(name, key) values(?, ?) on conflict do update set key = key returning id`,
					e.name, e.key).Scan(&id); err != nil {
					return err
				}
				fresh[e.series] = id
			}
			table := "raw"
			if e.change {
				table = "changes"
			}
			if _, err := tx.Exec(`insert or replace into `+table+` values(?, ?, ?)`, id, e.at, e.value); err != nil {
				return err
			}
		}
		return nil
	})
}

func (s *Store) transaction(work func(*sql.Tx) error) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()
	if err := work(tx); err != nil {
		return err
	}
	return tx.Commit()
}

const itsSeries = `series in (select id from series where name = ?1)`

// Prune applies every metric's pruning strategy. With load, which drops metrics that no longer
// exist, it is the only code that deletes history. Averages are written and what they replace is
// deleted in one transaction.
func (s *Store) Prune(now time.Time) error {
	if s.missing() != nil {
		return nil
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	return s.transaction(func(tx *sql.Tx) error {
		var err error
		do := func(q string, args ...any) {
			if err == nil {
				_, err = tx.Exec(q, args...)
			}
		}
		for name, m := range s.metrics {
			k := m.Keep
			switch {
			case k.changes > 0:
				do(`delete from changes where `+itsSeries+` and at < (select min(at) from (
					select at from changes newest where newest.series = changes.series order by at desc limit ?2))`, name, k.changes)
			case k.step > 0:
				cut := now.Add(-k.raw).UnixMilli()
				if k.bucket > 0 {
					bucket := k.bucket.Milliseconds()
					cut -= cut % bucket // only whole buckets
					do(`insert or replace into rolled select series, at / ?2 * ?2 as b, avg(v), min(v), max(v), count(*)
						from raw where `+itsSeries+` and at < ?3 group by series, b`, name, bucket, cut)
					do(`delete from rolled where `+itsSeries+` and at < ?2`, name, now.Add(-k.rolled).UnixMilli())
				}
				do(`delete from raw where `+itsSeries+` and at < ?2`, name, cut)
			}
		}
		return err
	})
}

// History is what is known of one metric between From and To, by key.
type History struct {
	Name string `json:"name"`
	From int64  `json:"from"`
	To   int64  `json:"to"`
	// StepMs is how long each of Points covers. A time without a point was not recorded.
	StepMs int64 `json:"stepMs,omitempty"`
	// Points of a Timeseries: when it begins, average, minimum, maximum.
	Points map[string][][4]float64 `json:"points,omitzero"`
	// Changes of the other kinds. The first may be from before From: it still held then.
	Changes map[string][]Change `json:"changes,omitzero"`
}

type Change struct {
	At    int64 `json:"at"`
	Value any   `json:"value"`
}

// History returns at most points steps of a Timeseries, or the changes of another kind.
func (s *Store) History(name string, from, to time.Time, points int) (History, error) {
	out := History{Name: name, From: from.UnixMilli(), To: to.UnixMilli()}
	if err := s.missing(); err != nil {
		return out, err
	}
	m, known := s.metrics[name]
	switch {
	case !known:
		return out, fmt.Errorf("unknown metric: %s", name)
	case !m.Keep.recorded():
		return out, Absent(name + " keeps no history")
	case out.To <= out.From || points < 1:
		return out, errors.New("a history needs a time that ends after it begins, and at least one point")
	}
	// What is waiting belongs to the answer.
	if err := s.Flush(); err != nil {
		return out, err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	if m.Keep.changes > 0 {
		err := s.changesOf(m, &out)
		return out, err
	}
	long := m.Keep.step.Milliseconds()
	if m.Keep.bucket > 0 && from.Before(time.Now().Add(-m.Keep.raw)) {
		long = m.Keep.bucket.Milliseconds() // only averages reach that far back
	}
	out.StepMs = max(long, (out.To-out.From+int64(points)-1)/int64(points))
	out.StepMs = (out.StepMs + long - 1) / long * long
	rows, err := s.db.Query(`select key, at / ?4 * ?4 as b, sum(avg * n) / sum(n), min(min), max(max) from (
			select series, at, v as avg, v as min, v as max, 1 as n from raw where `+itsSeries+` and at between ?2 and ?3
			union all select series, at, avg, min, max, n from rolled where `+itsSeries+` and at between ?2 and ?3
		) join series on id = series group by series, b order by b`, name, out.From, out.To, out.StepMs)
	if err != nil {
		return out, err
	}
	defer rows.Close()
	out.Points = map[string][][4]float64{}
	for rows.Next() {
		var key string
		var p [4]float64
		if err := rows.Scan(&key, &p[0], &p[1], &p[2], &p[3]); err != nil {
			return out, err
		}
		out.Points[key] = append(out.Points[key], p)
	}
	return out, rows.Err()
}

func (s *Store) changesOf(m Metric, out *History) error {
	rows, err := s.db.Query(`select key, at, v from changes join series on id = series where name = ?1 and at <= ?3
		and at >= coalesce((select max(at) from changes c where c.series = id and at <= ?2), ?2) order by at`, m.Name, out.From, out.To)
	if err != nil {
		return err
	}
	defer rows.Close()
	out.Changes = map[string][]Change{}
	for rows.Next() {
		var key string
		var c Change
		if err := rows.Scan(&key, &c.At, &c.Value); err != nil {
			return err
		}
		c.Value = m.stored(c.Value)
		out.Changes[key] = append(out.Changes[key], c)
	}
	return rows.Err()
}

// StateDir is where the history goes: $XDG_STATE_HOME/atmos.
func StateDir() (string, error) {
	if dir := os.Getenv("XDG_STATE_HOME"); strings.HasPrefix(dir, "/") {
		return filepath.Join(dir, "atmos"), nil
	}
	home, err := os.UserHomeDir()
	return filepath.Join(home, ".local/state/atmos"), err
}

// logLimit is how many of the changes made through atmosd are remembered.
const logLimit = 500

// note remembers a change made through atmosd, and what of its options is in the log is called: a headset
// that is unplugged can't be asked any more. Losing one is no reason to fail the change.
func (s *Store) note(name string, was, now any, options ...Option) {
	s.remember(name, was, now, "", nil, options)
}

// noteAction is note for what an action changed, and what takes that back. At the end of a trial, ends is how the
// thing was when it began.
func (s *Store) noteAction(name, what, ends string, back Args) {
	s.remember(name, nil, what, ends, back, nil)
}

func (s *Store) remember(name string, was, now any, ends string, back Args, options []Option) {
	if s.missing() != nil {
		return
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	show := func(v any) any {
		if v == nil {
			return nil
		}
		return fmt.Sprint(v)
	}
	var how any
	if back != nil {
		if text, err := json.Marshal(back); err == nil {
			how = string(text)
		}
	}
	added, err := s.db.Exec(`insert into log(at, name, was, now, back) values(?, ?, ?, ?, ?)`, time.Now().UnixMilli(), name, show(was), show(now), how)
	if err == nil {
		if id, err := added.LastInsertId(); err == nil {
			_ = s.settle(id, ends)
		}
	}
	// Changed needs the first and the last of each setting, and of each thing that an action changed.
	_, _ = s.db.Exec(`with each as (select id, name, case when `+ofOne+` then substr(now, 1, instr(now, ': ')) end as of from log)
		delete from log where id <= (select max(id) from log) - ?
		and id not in (select min(id) from each group by name, of union select max(id) from each group by name, of)`, logLimit)
	for _, o := range options {
		if o.Label != "" && o.Label != o.Value {
			_, _ = s.db.Exec(`insert or replace into names select ?1, ?2, ?3
				where exists (select 1 from log where name = ?1 and ?2 in (was, now))`, name, o.Value, o.Label)
		}
	}
	_, _ = s.db.Exec(`delete from names where not exists (select 1 from log where log.name = names.name and value in (was, now))`)
}

// had is whether the log has a setting at this value, before a change or after it.
func (s *Store) had(name string, value any) bool {
	if s.missing() != nil {
		return false
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	var there bool
	err := s.db.QueryRow(`select exists (select 1 from log where name = ? and ? in (was, now))`, name, fmt.Sprint(value)).Scan(&there)
	return err == nil && there
}

// called is what an option in the log was called, or its value.
func (s *Store) called(name string, value any) string {
	label := fmt.Sprint(value)
	if s.missing() == nil {
		s.writing.Lock()
		defer s.writing.Unlock()
		_ = s.db.QueryRow(`select label from names where name = ? and value = ?`, name, label).Scan(&label)
	}
	return label
}

// ofOne finds what an action says about one of several things: `Dell: 1 → 2` or `Dell: taken back`.
const ofOne = `(was is null and (now like '%: % → %' or now like '%: taken back'))`

// Changed is a setting that was changed through atmosd: what it was before the first change, and
// what the last one made it.
type Changed struct {
	Name string `json:"name"`
	// Of is which of several things an action changed, such as a display. Was and Now then are in the
	// words of the log.
	Of  string `json:"of,omitempty"`
	Was string `json:"was"`
	Now string `json:"now"`
	// WasCalled is what Was was called where it was chosen, if that is something else.
	WasCalled string `json:"was_called,omitempty"`
	// Back is what the action takes to make it as it was, as JSON.
	Back string `json:"back,omitempty"`
}

// Changed lists them in the order in which they were first changed.
func (s *Store) Changed() ([]Changed, error) {
	if err := s.missing(); err != nil {
		return nil, err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	found, err := s.db.Query(`select name, was, (select now from log l where l.name = f.name order by id desc limit 1),
		coalesce((select label from names n where n.name = f.name and value = was), '')
		from log f where id in (select min(id) from log group by name) and was is not null order by id`)
	if err != nil {
		return nil, err
	}
	defer found.Close()
	out := []Changed{}
	for found.Next() {
		var c Changed
		if err := found.Scan(&c.Name, &c.Was, &c.Now, &c.WasCalled); err != nil {
			return nil, err
		}
		out = append(out, c)
	}
	if err := found.Err(); err != nil {
		return nil, err
	}
	each, err := s.changedEach()
	return append(out, each...), err
}

// changedEach is Changed for the things that actions change one of.
func (s *Store) changedEach() ([]Changed, error) {
	found, err := s.db.Query(`select name, now, coalesce(back, '') from log where ` + ofOne + ` order by id`)
	if err != nil {
		return nil, err
	}
	defer found.Close()
	var out []Changed
	var before []string // the last change of each
	for found.Next() {
		var name, said, back string
		if err := found.Scan(&name, &said, &back); err != nil {
			return nil, err
		}
		at := strings.LastIndex(said, ": ")
		of, change := said[:at], said[at+2:]
		was, now, changed := strings.Cut(change, " → ")
		i := slices.IndexFunc(out, func(c Changed) bool { return c.Name == name && c.Of == of })
		switch {
		case changed && i < 0:
			out, before = append(out, Changed{Name: name, Of: of, Was: was, Now: now, Back: back}), append(before, was)
		case changed:
			out[i].Now, before[i] = now, was
		case i >= 0: // it was taken back
			out[i].Now = before[i]
		}
	}
	return out, found.Err()
}

func (s *Store) log() ([]Row, error) {
	if err := s.missing(); err != nil {
		return nil, err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	stands, err := s.stands()
	if err != nil {
		return nil, err
	}
	found, err := s.db.Query(`select id, at, name, was, now,
		(select label from names n where n.name = log.name and value = was),
		(select label from names n where n.name = log.name and value = now) from log order by id desc limit 100`)
	if err != nil {
		return nil, err
	}
	defer found.Close()
	var rows []Row
	for found.Next() {
		var id, at int64
		var name, now string
		var was, wasCalled, nowCalled sql.NullString
		if err := found.Scan(&id, &at, &name, &was, &now, &wasCalled, &nowCalled); err != nil {
			return nil, err
		}
		row := Row{"id": fmt.Sprint(id), "at": float64(at), "name": name, "now": now}
		for column, text := range map[string]sql.NullString{"was": was, "was_called": wasCalled, "now_called": nowCalled} {
			if text.Valid {
				row[column] = text.String
			}
		}
		if stands[id] {
			row["undo"] = true
		}
		rows = append(rows, row)
	}
	return rows, found.Err()
}
