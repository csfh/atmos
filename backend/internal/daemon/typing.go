package daemon

import (
	"context"

	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/terminal"
)

// typed answers a command of the terminal with what to print. The names are its words. Run waits for it, as it does for
// any change.
func (s *session) typed(ctx context.Context, req protocol.Request) {
	d := s.daemon
	atmosd := terminal.Atmosd{Metrics: d.Metrics, Engine: d.engine, Store: d.Store, Home: d.home()}
	d.changing.Go(func() {
		printed, err := atmosd.Run(ctx, req.Names)
		s.answer(req, printed, err)
	})
}
