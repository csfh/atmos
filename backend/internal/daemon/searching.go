package daemon

import (
	"context"
	"errors"
	"strings"

	"github.com/csfh/atmos/backend/internal/live"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/search"
	"github.com/csfh/atmos/backend/internal/view"
)

// searchFor answers with what a search finds for the query, which is the key: the results, and when there are none, what
// to say instead. It reads the things of this machine first, so that they are there to find.
func (s *session) searchFor(ctx context.Context, req protocol.Request) {
	s.later(req, func() (any, error) {
		ctx, cancel := context.WithTimeout(ctx, answerWithin)
		defer cancel()
		now, err := s.readMachine(ctx, search.Metrics)
		if err != nil {
			return nil, err
		}
		return search.Find(live.WithLast(s.daemon.engine, now), req.Key), nil
	})
}

// openSearch sends the client what a search finds, and again whenever that is something else, for somebody who is typing
// the query. It is the key, and may be empty as long as nothing is typed.
func (s *session) openSearch(_ context.Context, req protocol.Request) {
	if had := s.open.search.Load(); had != nil {
		had.Ask(req.Key)
		s.send(protocol.OK(req.ID, nil))
		return
	}
	next, err := live.SearchFor(s.daemon.engine, s.daemon.home(), req.Key, func(f view.Found) {
		s.send(protocol.Event{Event: "found", Result: f})
	})
	if err != nil {
		s.refuse(req, err)
		return
	}
	s.open.search.Store(next)
	s.send(protocol.OK(req.ID, nil))
}

// closeSearch ends that.
func (s *session) closeSearch(_ context.Context, req protocol.Request) {
	if had := s.open.search.Swap(nil); had != nil {
		had.Close()
	}
	s.send(protocol.OK(req.ID, nil))
}

// menuAsk is what search.options is asked: the query, and for a menu of a list row, which pick of the row. A plain text
// is only the query.
type menuAsk struct {
	query, pick string
}

// askOfMenu reads the value of search.options: nothing, a text, or an object with "query" and "pick".
func askOfMenu(value any) (menuAsk, error) {
	switch v := value.(type) {
	case nil:
		return menuAsk{}, nil
	case string:
		return menuAsk{query: v}, nil
	case map[string]any:
		query, qok := v["query"].(string)
		pick, pok := v["pick"].(string)
		if (v["query"] != nil && !qok) || (v["pick"] != nil && !pok) {
			return menuAsk{}, errors.New("the query and the pick are texts")
		}
		return menuAsk{query, pick}, nil
	}
	return menuAsk{}, errors.New("search.options takes the query as a text, or an object with query and pick")
}

// searchOptions answers with the options of a menu that a query finds. The key is a choice setting, whose menu is the
// setting's own, or the place of a row of a list, whose menu is a pick of that row, named by "pick". Without a query,
// all of them.
func (s *session) searchOptions(ctx context.Context, req protocol.Request) {
	ask, err := askOfMenu(req.Value)
	if err != nil {
		s.refuse(req, metric.Misasked(err))
		return
	}
	_, setting := metric.Named(req.Key)
	row := strings.HasPrefix(req.Key, "list ")
	if !setting && !row {
		s.refuse(req, metric.Misasked(errors.New("there is no menu "+req.Key)))
		return
	}
	s.later(req, func() (any, error) {
		ctx, cancel := context.WithTimeout(ctx, answerWithin)
		defer cancel()
		now, err := s.readMachine(ctx, menuNeeds(req.Key, setting))
		if err != nil {
			return nil, err
		}
		options, ok := menuOf(now, req.Key, ask.pick, setting)
		if !ok {
			return nil, metric.Misasked(errors.New("there is no menu " + req.Key + " " + ask.pick))
		}
		return map[string]any{"options": search.Options(options, ask.query)}, nil
	})
}

// menuNeeds are the metrics a menu is made of: the setting's own, or all that a row of a list can be made of.
func menuNeeds(key string, setting bool) []string {
	if setting {
		return []string{key}
	}
	return search.Needs()
}

// menuOf are the options of the menu at a key: a setting's, or a row's pick.
func menuOf(now machine.Machine, key, pick string, setting bool) ([]metric.Option, bool) {
	if setting {
		return search.Menu(now, key), true
	}
	return search.RowMenu(now, key, pick)
}
