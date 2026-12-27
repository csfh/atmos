package daemon

import (
	"context"
	"errors"

	"github.com/csfh/atmos/backend/internal/live"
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

// seekInList searches a list of the page that is open, and again whenever its rows are others. The key is that of the
// list, and the value what is typed. Without that the search is over.
func (s *session) seekInList(_ context.Context, req protocol.Request) {
	query, ok := req.Value.(string)
	page := s.open.page.Load()
	if !ok && req.Value != nil || page == nil {
		s.refuse(req, metric.Misasked(errors.New("a list is searched for a text while its page is open")))
		return
	}
	page.Seek(req.Key, query)
	s.send(protocol.OK(req.ID, nil))
}

// menuAsk is what search.options is asked: the query, and for the menu of a row, which row of the list it is and what
// the menu is called. A plain text is only the query.
type menuAsk struct {
	query, entry, pick string
}

// askOfMenu reads the value of search.options: nothing, a text, or an object with "query", "entry" and "pick".
func askOfMenu(value any) (ask menuAsk, err error) {
	switch v := value.(type) {
	case nil:
		return ask, nil
	case string:
		return menuAsk{query: v}, nil
	case map[string]any:
		for name, into := range map[string]*string{"query": &ask.query, "entry": &ask.entry, "pick": &ask.pick} {
			text, ok := v[name].(string)
			if v[name] != nil && !ok {
				return ask, errors.New("the " + name + " is a text")
			}
			*into = text
		}
		return ask, nil
	}
	return ask, errors.New("search.options takes the query as a text, or an object with query, entry and pick")
}

// searchOptions answers with the options of a menu that a query finds, or all of them without one. The key is that of an
// item on the page that is open, or a setting that has choices.
func (s *session) searchOptions(ctx context.Context, req protocol.Request) {
	ask, err := askOfMenu(req.Value)
	if err != nil {
		s.refuse(req, metric.Misasked(err))
		return
	}
	found := func(all []metric.Option) any { return map[string]any{"options": search.Options(all, ask.query)} }
	if options, ok := search.MenuOn(s.open.shown(), req.Key, ask.entry, ask.pick); ok {
		s.send(protocol.OK(req.ID, found(options)))
		return
	}
	if _, setting := metric.Named(req.Key); !setting {
		s.refuse(req, metric.Misasked(errors.New("there is no menu "+req.Key)))
		return
	}
	s.later(req, func() (any, error) {
		ctx, cancel := context.WithTimeout(ctx, answerWithin)
		defer cancel()
		now, err := s.readMachine(ctx, []string{req.Key})
		if err != nil {
			return nil, err
		}
		return found(search.Menu(now, req.Key)), nil
	})
}
