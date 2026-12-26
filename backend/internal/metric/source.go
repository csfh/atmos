package metric

import "time"

// Source says when to read again: a D-Bus Service that signals, or Every so often.
type Source interface{ source() }

// Service is a system D-Bus service. Its metrics are read when it signals, starts or stops.
type Service string

type beat time.Duration

// Every reads on a beat. It is for things that can't say when they change.
func Every(d time.Duration) Source { return beat(d) }

type collecting struct{}

// Collecting is the engine's own switch for reading in the background.
var Collecting Source = collecting{}

type logging struct{}

// Log is the engine's own list of the changes that were made.
var Log Source = logging{}

func (logging) source()    {}
func (Service) source()    {}
func (beat) source()       {}
func (collecting) source() {}
