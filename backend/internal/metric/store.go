package metric

import (
	"database/sql"
	"fmt"
	"sync"
)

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
