package daemon

import (
	"context"
	"errors"

	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// moveDisplay answers with where the displays would be if the one that is the key was moved. Nothing is changed by it.
func (s *session) moveDisplay(ctx context.Context, req protocol.Request) {
	var move drawings.Move
	if err := decode(req.Value, &move); err != nil || req.Key == "" {
		s.refuse(req, metric.Misasked(errors.New("displays.move takes a display, and how far it is moved")))
		return
	}
	s.later(req, func() (any, error) {
		ctx, cancel := context.WithTimeout(ctx, answerWithin)
		defer cancel()
		m, err := s.readMachine(ctx, []string{"displays.connected"})
		if err != nil {
			return nil, err
		}
		return drawings.Rearranged(m, req.Key, move), nil
	})
}
