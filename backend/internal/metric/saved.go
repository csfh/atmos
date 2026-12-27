package metric

import (
	"cmp"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
)

// unsaved tells that the list of changes on disk isn't as it should be. That is no reason to fail a change.
func unsaved(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: the list of changes:", err)
	}
}

// remember has a change on disk as it is now.
func (s *Store) remember(c *made) {
	if s.missing() != nil {
		return
	}
	saved := *c
	if c.secret {
		saved.Undo, saved.Redo = nil, nil
	}
	text, err := json.Marshal(saved)
	if err != nil {
		unsaved(err)
		return
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	_, err = s.db.Exec(`insert or replace into journal values(?, ?)`, c.id, string(text))
	unsaved(err)
}

func (s *Store) forget(id int64) {
	if s.missing() != nil {
		return
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	_, err := s.db.Exec(`delete from journal where id = ?`, id)
	unsaved(err)
}

// journal is what is on disk, in the order in which it was made.
func (s *Store) journal() []*made {
	if s.missing() != nil {
		return nil
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	rows, err := s.db.Query(`select id, change from journal order by id`)
	if err != nil {
		unsaved(err)
		return nil
	}
	defer rows.Close()
	var all []*made
	for rows.Next() {
		var id int64
		var text string
		c := &made{}
		err := rows.Scan(&id, &text)
		if err == nil {
			err = json.Unmarshal([]byte(text), c)
		}
		if err != nil {
			unsaved(err)
			continue
		}
		c.id = id
		all = append(all, c)
	}
	unsaved(rows.Err())
	return all
}

// takeOver makes the journal of the log that Atmos had up to 0.4. That one was only text, with a line more for each
// change that was taken back.
func (s *Store) takeOver() error {
	var had, undoes, named bool
	if err := s.db.QueryRow(`select exists (select 1 from sqlite_master where name = 'log'),
		exists (select 1 from pragma_table_info('log') where name = 'undone'),
		exists (select 1 from sqlite_master where name = 'names')`).Scan(&had, &undoes, &named); err != nil || !had {
		return err
	}
	columns, label := "null, null", "null"
	if undoes {
		columns = "back, undone"
	}
	if named {
		label = "(select label from names n where n.name = log.name and value = log.%s)"
	}
	called := func(which string) string { return strings.ReplaceAll(label, "%s", which) }
	rows, err := s.db.Query(`select id, at, name, cast(was as text), cast(now as text), ` + columns + `, ` + called("was") + `, ` + called("now") + ` from log order by id`)
	if err != nil {
		return err
	}
	defer rows.Close()
	var all []*made
	for rows.Next() {
		c := &made{}
		var was, back, wasCalled, nowCalled sql.NullString
		var undone sql.NullInt64
		var now string
		if err := rows.Scan(&c.id, &c.At, &c.Name, &was, &now, &back, &undone, &wasCalled, &nowCalled); err != nil {
			return err
		}
		c.Turn, c.WasCalled, c.NowCalled, c.Undone = c.id, wasCalled.String, nowCalled.String, undone.Valid
		// A change that puts back what another one did was a line of its own, and took itself out of what can be undone.
		if undone.Int64 != c.id && s.reads(c, was, now, back.String) {
			all = append(all, c)
		}
	}
	if err := errors.Join(rows.Err(), rows.Close()); err != nil {
		return err
	}
	return s.transaction(func(tx *sql.Tx) error {
		for _, c := range all {
			text, err := json.Marshal(c)
			if err != nil {
				return err
			}
			if _, err := tx.Exec(`insert or ignore into journal values(?, ?)`, c.id, string(text)); err != nil {
				return err
			}
		}
		_, err := tx.Exec(`drop table log; drop table if exists names`)
		return err
	})
}

// reads fills in what a line of the old log says of a change, if that is one.
func (s *Store) reads(c *made, was sql.NullString, now, back string) bool {
	if was.Valid {
		c.Was, c.Now = &was.String, &now
		m := s.metrics[c.Name]
		c.WasCalled, c.NowCalled = cmp.Or(c.WasCalled, m.called(was.String, nil)), cmp.Or(c.NowCalled, m.called(now, nil))
		if v, err := m.logged(was.String); err == nil {
			c.Undo = []Step{{Name: c.Name, Value: v}}
		}
		if v, err := m.logged(now); err == nil {
			c.Redo = []Step{{Name: c.Name, Value: v}}
		}
		return true
	}
	c.Of = now
	if at := strings.LastIndex(now, ": "); at >= 0 {
		switch of, what := now[:at], now[at+2:]; what {
		case "On", "Off":
			from := map[string]string{"On": "Off", "Off": "On"}[what]
			c.Of, c.Was, c.Now = of, &from, &what
		case "taken back":
			return false
		default:
			if from, to, ok := strings.Cut(what, " → "); ok {
				c.Of, c.Was, c.Now = of, &from, &to
			} else {
				c.Of, c.Now = of, &what
			}
		}
	}
	var with Args
	if back != "" && json.Unmarshal([]byte(back), &with) == nil {
		c.Undo = []Step{{Name: c.Name, With: with}}
	}
	return true
}

// logged is a value as the old log has it, which is all text, with its type again.
func (m Metric) logged(text string) (any, error) {
	var value any = text
	var err error
	switch m.Kind {
	case KindToggle:
		value, err = strconv.ParseBool(text)
	case KindLevel:
		value, err = strconv.ParseFloat(text, 64)
	}
	if err != nil {
		return nil, fmt.Errorf("%s can't be %q", m.Name, text)
	}
	return value, m.writes(value)
}
