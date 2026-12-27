package daemon

import (
	"context"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/search"
)

// catalogue answers with what there is to read, to set and to run, each with what the pages call it. With a key it is
// only what begins with that, or else what a search finds for it.
func (s *session) catalogue(_ context.Context, req protocol.Request) {
	found := search.Names(s.daemon.Metrics, req.Key)
	all := metric.Catalogue(found.Metrics, found.Actions)
	for _, kind := range all {
		for _, one := range kind {
			name, _ := one["name"].(string)
			one["called"] = pages.NameOf(name).String()
		}
	}
	s.send(protocol.OK(req.ID, all))
}
