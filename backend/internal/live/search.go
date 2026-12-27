package live

import (
	"reflect"
	"sync"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/search"
	"github.com/csfh/atmos/backend/internal/view"
)

// Search is a search that somebody is typing.
type Search struct {
	*feed
	send func(view.Found)

	telling sync.Mutex
	query   string
	sent    *view.Found
}

// SearchFor sends what is found, and again whenever that is something else, until it is closed. It begins with what is
// known, as reading some of the things there are takes seconds.
func SearchFor(engine *metric.Engine, home, query string, send func(view.Found)) (*Search, error) {
	s := &Search{send: send, query: query}
	s.telling.Lock()
	feed, err := follow(engine, search.Metrics, home, s.Tell)
	s.feed = feed
	s.telling.Unlock()
	if err != nil {
		return nil, err
	}
	s.Tell()
	return s, nil
}

// Close ends it. What is being sent may still arrive.
func (s *Search) Close() { s.stop() }

// Ask goes on with another query.
func (s *Search) Ask(query string) {
	s.telling.Lock()
	s.query = query
	s.telling.Unlock()
	s.Tell()
}

// Tell sends what is found at once if it is something else.
func (s *Search) Tell() {
	s.telling.Lock()
	defer s.telling.Unlock()
	now := search.Find(WithLast(s.engine, s.machine()), s.query)
	if s.sent == nil || !reflect.DeepEqual(now, *s.sent) {
		s.sent = &now
		s.send(now)
	}
}

// WithLast is the machine with all else that a search looks at, as it was when it was read last. What was never read
// is only not known to be missing.
func WithLast(engine *metric.Engine, m machine.Machine) machine.Machine {
	for _, name := range search.Needs() {
		if _, there := m.Readings[name]; there {
			continue
		}
		if last, ok := engine.Last(name); ok {
			m.Readings[name] = last
		}
	}
	return m
}
