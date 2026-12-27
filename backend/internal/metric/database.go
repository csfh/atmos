package metric

import (
	"database/sql"
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"

	_ "modernc.org/sqlite" // SQLite itself, compiled in
)

const schema = `
create table if not exists series(id integer primary key, name text not null, key text not null, unique(name, key));
create table if not exists raw(series int, at int, v real, primary key(series, at)) without rowid;
create table if not exists rolled(series int, at int, avg real, min real, max real, n int, primary key(series, at)) without rowid;
create table if not exists changes(series int, at int, v, primary key(series, at)) without rowid;
create table if not exists journal(id integer primary key, change text not null);
create table if not exists meta(key text primary key, value) without rowid;`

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
	if err := s.takeOver(); err != nil {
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
