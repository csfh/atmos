package metric

import (
	"database/sql"
	"encoding/json"
	"errors"
	"strings"
)

// made is a change in the log.
type made struct {
	id     int64
	name   string
	was    sql.NullString
	now    string
	back   Args
	undone bool
}

// change is which of several things it was made to, if any, and from what to what. It is not ok when the log
// doesn't say so, as of something that was added.
func (c made) change() (of, from, to string, ok bool) {
	if c.was.Valid {
		return "", c.was.String, c.now, true
	}
	at := strings.LastIndex(c.now, ": ")
	if at < 0 {
		return "", "", "", false
	}
	of, what := c.now[:at], c.now[at+2:]
	switch what {
	case "On":
		return of, "Off", what, true
	case "Off":
		return of, "On", what, true
	case takenBack:
		return of, "", "", true
	}
	from, to, ok = strings.Cut(what, " → ")
	return of, from, to, ok
}

// takenBack is what the log says once a trial has ended.
const takenBack = "taken back"

// addUndo adds what an older history doesn't have: what takes a change back, and whether it still stands.
func (s *Store) addUndo() error {
	var had bool
	if err := s.db.QueryRow(`select exists (select 1 from pragma_table_info('log') where name = 'undone')`).Scan(&had); err != nil || had {
		return err
	}
	for _, q := range []string{`alter table log add column back text`, `alter table log add column undone int`} {
		if _, err := s.db.Exec(q); err != nil && !strings.Contains(err.Error(), "duplicate column") {
			return err
		}
	}
	all, err := s.made(`order by id`)
	for _, c := range all {
		err = errors.Join(err, s.settle(c.id, ""))
	}
	return err
}

// made reads changes of the log. The caller holds writing, or is the only one there is.
func (s *Store) made(which string, args ...any) ([]made, error) {
	found, err := s.db.Query(`select id, name, was, now, back, undone is not null from log `+which, args...)
	if err != nil {
		return nil, err
	}
	defer found.Close()
	var all []made
	for found.Next() {
		var c made
		var back sql.NullString
		if err := found.Scan(&c.id, &c.name, &c.was, &c.now, &back, &c.undone); err != nil {
			return nil, err
		}
		if back.Valid && json.Unmarshal([]byte(back.String), &c.back) != nil {
			c.back = nil
		}
		all = append(all, c)
	}
	return all, found.Err()
}

// settle marks the changes that no longer stand after this one. One that has a thing as it was before an earlier
// change takes that back, and all since, however it was made: with a button, by a program, or by hand. Then none of them is
// left to undo, and neither is this one. The end of a trial doesn't say in the log how things are then: ends does, or
// it was only the change before.
func (s *Store) settle(id int64, ends string) error {
	all, err := s.made(`where id <= ? and name = (select name from log where id = ?) and undone is null order by id desc`, id, id)
	if err != nil || len(all) == 0 {
		return err
	}
	last := all[0]
	of, from, to, ok := last.change()
	if !ok {
		return nil
	}
	ended := !last.was.Valid && strings.HasSuffix(last.now, ": "+takenBack)
	if !ended && from == to { // it changed nothing, so the one before it is still there to undo
		_, err := s.db.Exec(`update log set undone = id where id = ?`, last.id)
		return err
	}
	if ended {
		to = ends
	}
	gone := []int64{last.id}
	for _, c := range all[1:] {
		which, from, _, ok := c.change()
		if !ok || which != of {
			continue
		}
		gone = append(gone, c.id)
		if from == to || ended && ends == "" {
			for _, id := range gone {
				if _, err := s.db.Exec(`update log set undone = ? where id = ?`, last.id, id); err != nil {
					return err
				}
			}
			return nil
		}
	}
	return nil
}

// undid marks a change that was undone, where the log doesn't show it: some devices can't be read back, and seem to go
// from what they were to the same.
func (s *Store) undid(id int64) error {
	if err := s.missing(); err != nil {
		return err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	_, err := s.db.Exec(`update log set undone = (select max(id) from log) where id = ? and undone is null`, id)
	return err
}

// stands has the changes that can be undone as far as the log knows: the last one of each thing, of those that
// were not taken back. What was before it can be undone after it.
func (s *Store) stands() (map[int64]bool, error) {
	all, err := s.made(`where undone is null order by id desc`)
	out, seen := map[int64]bool{}, map[[2]string]bool{}
	for _, c := range all {
		of, from, to, ok := c.change()
		at := [2]string{c.name, of}
		if !ok || seen[at] {
			continue
		}
		seen[at] = true
		out[c.id] = from != to && (c.was.Valid || c.back != nil)
	}
	return out, err
}

// standing is a change that can be undone, or why it can't be.
func (s *Store) standing(id string) (made, error) {
	if err := s.missing(); err != nil {
		return made{}, err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	found, err := s.made(`where id = ?`, id)
	if err != nil {
		return made{}, err
	}
	if len(found) == 0 {
		return made{}, errors.New("this change is not in the log")
	}
	c := found[0]
	if c.undone {
		return c, errors.New("this change was already undone")
	}
	stands, err := s.stands()
	if err != nil {
		return c, err
	}
	if can, last := stands[c.id]; !last {
		if _, _, _, ok := c.change(); ok {
			return c, errors.New("it was changed again since, so undo that first")
		}
		return c, errors.New("this change can't be undone")
	} else if !can {
		return c, errors.New("this change can't be undone")
	}
	return c, nil
}
