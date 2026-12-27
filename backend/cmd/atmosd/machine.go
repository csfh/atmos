package main

import "github.com/csfh/atmos/backend/internal/metric"

// machine is the real one, or a made-up one below a root.
type machine struct {
	root     string
	obliging bool
}

func (m machine) metrics() []metric.Metric {
	if m.root != "" && m.obliging {
		return metric.Obliging(metric.All())
	}
	return metric.All()
}
