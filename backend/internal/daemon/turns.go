package daemon

import (
	"context"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// change answers once a change to the machine has worked or failed. It goes on when the client leaves meanwhile, and
// Run waits for it, so nothing is left half done. What was changed although it failed is in the list of changes.
func (s *session) change(req protocol.Request, do func() (metric.Done, error)) {
	s.daemon.changing.Go(func() {
		had := pages.Listed(s.open.shown(), req.Key)
		done, err := do()
		s.open.tell(context.Background())
		s.answer(req, s.tellOf(req, done, had), err)
	})
}

// inTurn is change for what is remembered. What the client had undone before is undone first: that may be the same
// setting. Changes don't wait for each other.
func (s *session) inTurn(req protocol.Request, do func() (metric.Done, error)) {
	s.once(s.turned, req, do)
}

// afterAll undoes or redoes a change, once all is over that the client asked for earlier: what is to be undone may
// still be under way.
func (s *session) afterAll(req protocol.Request, do func(id string) (metric.Done, error)) {
	s.once(s.asked, req, func() (metric.Done, error) { return do(req.Key) })
	s.turned = s.asked
}

// once is change that begins when `first` is closed. s.asked is then closed when this is over, and all before it.
func (s *session) once(first <-chan struct{}, req protocol.Request, do func() (metric.Done, error)) {
	before, over := s.asked, make(chan struct{})
	s.asked = over
	s.change(req, func() (metric.Done, error) {
		defer s.daemon.changing.Go(func() { <-before; close(over) })
		<-first
		return do()
	})
}
