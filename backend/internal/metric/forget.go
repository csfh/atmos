package metric

import (
	"database/sql"
	"time"
)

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
