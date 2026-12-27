package daemon

import (
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/words"
)

func (s *session) refuse(req protocol.Request, err error) {
	answer := protocol.Err(req.ID, metric.Code(err), metric.Why(err))
	answer.Error.Says = words.Sentence(answer.Error.Message)
	answer.Error.About = metric.Subject(err)
	s.send(answer)
}

func (s *session) answer(req protocol.Request, result any, err error) {
	if err != nil {
		s.refuse(req, err)
		return
	}
	s.send(protocol.OK(req.ID, result))
}

// later answers what takes a while to read, and lets the client ask for more meanwhile.
func (s *session) later(req protocol.Request, read func() (any, error)) {
	go func() {
		result, err := read()
		s.answer(req, result, err)
	}()
}
