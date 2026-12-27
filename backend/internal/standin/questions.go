package standin

import (
	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/search"
	"github.com/csfh/atmos/backend/internal/view"
)

func (s *Standin) checkDialog(req protocol.Request) error {
	var ask entering.Ask
	if err := read(req.Value, &ask); err != nil {
		return err
	}
	return s.answer(req, entering.Check(s.on, ask))
}

func (s *Standin) searchOptions(req protocol.Request) error {
	var ask struct{ Query, Entry, Pick string }
	if err := read(req.Value, &ask); err != nil {
		return err
	}
	options, ok := search.MenuOn(s.open.told, req.Key, ask.Entry, ask.Pick)
	if !ok {
		return s.send(protocol.Err(req.ID, "invalid", "there is no menu "+req.Key))
	}
	return s.answer(req, search.InMenu(options, ask.Query))
}

func (s *Standin) moveDisplay(req protocol.Request) error {
	var move drawings.Move
	if err := read(req.Value, &move); err != nil {
		return err
	}
	return s.answer(req, drawings.Rearranged(s.on, req.Key, move))
}

// typed answers with what the window asks where the desktop has no dialog for this file.
func (s *Standin) typed(req protocol.Request) error {
	var what view.File
	if err := read(req.Value, &what); err != nil {
		return err
	}
	return s.answer(req, what.ByPath())
}
