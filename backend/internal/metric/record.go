package metric

import (
	"database/sql"
	"maps"
)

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
	fresh := map[series]int64{}
	err := s.transaction(func(tx *sql.Tx) error {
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
	if err == nil {
		maps.Copy(s.ids, fresh)
	}
	return err
}
