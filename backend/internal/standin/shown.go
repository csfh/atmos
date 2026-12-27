package standin

import (
	"errors"
	"reflect"

	"github.com/csfh/atmos/backend/internal/charts"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/search"
	"github.com/csfh/atmos/backend/internal/view"
)

// shown is what the window has open, and what it was told of that last.
type shown struct {
	page   *pages.Page
	told   view.Page
	charts []view.Plot
	// seeks are the queries of its lists, by their keys.
	seeks  map[string]string
	sought map[string]view.Sought

	around bool
	frame  *view.Frame

	query *string
	found *view.Found
}

func (s *Standin) openFrame(protocol.Request) error {
	s.open.around, s.open.frame = true, nil
	return nil
}

func (s *Standin) openPage(req protocol.Request) error {
	page, ok := pages.Named(req.Key)
	if !ok {
		return errors.New("there is no such page")
	}
	s.open.page, s.open.told, s.open.charts = &page, view.Page{}, nil
	s.open.seeks, s.open.sought = map[string]string{}, map[string]view.Sought{}
	return nil
}

func (s *Standin) seek(req protocol.Request) error {
	query, _ := req.Value.(string)
	delete(s.open.sought, req.Key)
	if s.open.seeks[req.Key] = query; query == "" {
		delete(s.open.seeks, req.Key)
	}
	return nil
}

func (s *Standin) openSearch(req protocol.Request) error {
	s.open.query, s.open.found = &req.Key, nil
	return nil
}

func (s *Standin) closeSearch(protocol.Request) error {
	s.open.query, s.open.found = nil, nil
	return nil
}

// tell says all that is new in what the window has open, and then that this was it.
func (s *Standin) tell(protocol.Request) error {
	err := errors.Join(s.tellPage(), s.tellCharts(), s.tellFrame(), s.tellFound())
	return errors.Join(err, s.event("told", nil))
}

func (s *Standin) tellPage() error {
	if s.open.page == nil {
		return nil
	}
	var err error
	now := s.open.page.Show(s.on)
	if update, any := now.Since(s.open.told); any {
		s.open.told = now
		err = s.event("page", update)
	}
	for list, query := range s.open.seeks {
		now := search.InList(s.open.told, list, query)
		if had, told := s.open.sought[list]; !told || !reflect.DeepEqual(now, had) {
			s.open.sought[list] = now
			err = errors.Join(err, s.event("sought", now))
		}
	}
	return err
}

// tellCharts leaves out those whose past nobody has told: they are still on their way.
func (s *Standin) tellCharts() error {
	if s.open.page == nil {
		return nil
	}
	name, _ := s.on.Text(charts.Setting)
	var now []view.Plot
	for _, metric := range s.open.page.Charts() {
		had, there := s.past[metric]
		if !there {
			continue
		}
		var failed error
		if had.Error != "" {
			failed = errors.New(had.Error)
		}
		now = append(now, charts.Of(s.on, metric, charts.SpanNamed(name), had.History, failed))
	}
	if reflect.DeepEqual(now, s.open.charts) {
		return nil
	}
	s.open.charts = now
	return s.event("charts", now)
}

func (s *Standin) tellFrame() error {
	if !s.open.around {
		return nil
	}
	now := pages.Frame(s.on)
	if s.open.frame != nil && reflect.DeepEqual(now, *s.open.frame) {
		return nil
	}
	s.open.frame = &now
	return s.event("frame", now)
}

func (s *Standin) tellFound() error {
	if s.open.query == nil {
		return nil
	}
	now := search.Find(s.on, *s.open.query)
	if s.open.found != nil && reflect.DeepEqual(now, *s.open.found) {
		return nil
	}
	s.open.found = &now
	return s.event("found", now)
}
