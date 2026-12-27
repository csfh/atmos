package metric

import (
	"errors"
	"time"
)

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

// Change is a value that a metric took, and when.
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
		return out, unknownMetric(name)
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

const itsSeries = `series in (select id from series where name = ?1)`
