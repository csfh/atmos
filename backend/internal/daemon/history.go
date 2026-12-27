package daemon

import (
	"errors"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// usualPoints is how many metrics.history has of a span if it isn't told, and mostPoints how many at most.
const usualPoints, mostPoints = 300, 2000

func (d *Daemon) history(req protocol.Request) (any, error) {
	if len(req.Names) != 1 {
		return nil, metric.Misasked(errors.New("metrics.history takes one name"))
	}
	to := time.Now()
	if req.Until != 0 {
		to = time.UnixMilli(req.Until)
	}
	points := req.Points
	if points == 0 {
		points = usualPoints
	}
	found, err := d.Store.History(req.Names[0], time.UnixMilli(req.Since), to, min(points, mostPoints))
	return map[string]any{"history": found}, err
}
