package standin

import (
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// note keeps what the window asks for until a test says what comes of it. The value is that request.
func (s *Standin) note(req protocol.Request) error {
	var of protocol.Request
	if err := read(req.Value, &of); err != nil {
		return err
	}
	s.asked[req.ID] = pages.Asked{Op: of.Op, Key: of.Key, Value: of.Value, Had: pages.Listed(s.open.told, of.Key)}
	return nil
}

// done says that what was asked for with this id was done. The value is what came of it.
func (s *Standin) done(req protocol.Request) error {
	var done metric.Done
	if err := read(req.Value, &done); err != nil {
		return err
	}
	asked := s.asked[req.ID]
	if asked.Op == "metrics.set" {
		s.readBack(asked.Key, asked.Value)
	}
	// What it did is told first, as atmosd does.
	if err := s.tellPage(); err != nil {
		return err
	}
	return s.answer(req, map[string]*view.Outcome{"outcome": pages.Said(s.on, s.open.told, asked, done)})
}

// failed says that it wasn't, and why. The value is that error.
func (s *Standin) failed(req protocol.Request) error {
	var why protocol.Error
	if err := read(req.Value, &why); err != nil {
		return err
	}
	why.Says = words.Sentence(why.Message)
	return s.send(protocol.Answer{ID: req.ID, Error: &why})
}

// readBack has a setting read as what it was set to, as atmosd does before it answers.
func (s *Standin) readBack(name string, value any) {
	now := s.on.Reading(name)
	now.State, now.Reason, now.Lacks, now.Mend = metric.OK, "", "", nil
	now.Values = metric.Values{"": value}
	s.on = machinetest.With(s.on, name, now)
}
