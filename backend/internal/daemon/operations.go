package daemon

import (
	"context"
	"errors"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// answerWithin is how long metrics.get waits for a first reading.
const answerWithin = 5 * time.Second

// operations is everything that a client can ask for. Each is called by the session's reader, so what takes a while
// is for later or change.
var operations = map[string]func(*session, context.Context, protocol.Request){
	"version": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, protocol.Version))
	},
	"daemon.stop": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, nil))
		s.daemon.stop(nil)
	},
	"daemon.restart": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, nil))
		s.daemon.restart()
	},

	"metrics.list": (*session).catalogue,
	"metrics.get": func(s *session, ctx context.Context, req protocol.Request) {
		s.later(req, func() (any, error) {
			ctx, cancel := context.WithTimeout(ctx, answerWithin)
			defer cancel()
			readings, err := s.daemon.engine.Get(ctx, req.Names)
			return map[string]any{"readings": readings}, err
		})
	},
	"metrics.watch": (*session).watch,
	"metrics.refresh": func(s *session, _ context.Context, req protocol.Request) {
		s.daemon.engine.Refresh()
		s.send(protocol.OK(req.ID, nil))
	},
	"metrics.history": func(s *session, _ context.Context, req protocol.Request) {
		s.later(req, func() (any, error) { return s.daemon.history(req) })
	},

	"pages.list": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, map[string]any{"groups": pages.Catalogue()}))
	},
	"pages.get":      (*session).showPage,
	"pages.open":     (*session).openPage,
	"pages.near":     (*session).readAhead,
	"pages.close":    (*session).closeAll,
	"pages.search":   (*session).seekInList,
	"frame.open":     (*session).openFrame,
	"search":         (*session).searchFor,
	"search.open":    (*session).openSearch,
	"search.close":   (*session).closeSearch,
	"search.options": (*session).searchOptions,
	"pictures.get": func(s *session, _ context.Context, req protocol.Request) {
		s.later(req, func() (any, error) {
			known, ok := req.Value.(map[string]any)
			if !ok {
				return nil, metric.Misasked(errors.New("pictures.get takes the version that is known of each file, or an empty one"))
			}
			return map[string]any{"pictures": pictures(s.daemon.Root, known)}, nil
		})
	},

	"fonts.code": (*session).codeFont,

	"files.choose":  (*session).chooseFile,
	"displays.move": (*session).moveDisplay,

	"dialog.check": (*session).checkDialog,
	"slider.read":  (*session).readSlider,

	// A command of the terminal, as `atmos` passes it on.
	"typed": (*session).typed,

	"window.open": (*session).openWindow,
	// The window that was called is there. Its key is the call.
	"window.came": func(s *session, _ context.Context, req protocol.Request) {
		s.answer(req, nil, metric.Misasked(s.daemon.windows.came(req.Key)))
	},
	"window.last": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, map[string]any{"window": s.daemon.lastWindow()}))
	},
	"window.keep": func(s *session, _ context.Context, req protocol.Request) {
		text, ok := req.Value.(string)
		if !ok {
			s.refuse(req, metric.Misasked(errors.New("window.keep takes a text")))
			return
		}
		s.answer(req, nil, s.daemon.keepWindow(text))
	},

	"metrics.set": func(s *session, _ context.Context, req protocol.Request) {
		s.inTurn(req, func() (metric.Done, error) { return s.daemon.engine.Set(req.Key, req.Value) })
	},
	"actions.run": func(s *session, _ context.Context, req protocol.Request) {
		args, ok := req.Value.(map[string]any)
		if !ok && req.Value != nil {
			s.refuse(req, metric.Misasked(errors.New("actions.run takes its arguments by name")))
			return
		}
		run := func() (metric.Done, error) { return s.daemon.engine.Do(req.Key, args) }
		if !metric.Remembered(req.Key) { // looking for updates takes a while, and leaves nothing to undo
			s.change(req, run)
			return
		}
		s.inTurn(req, run)
	},

	// Each of these takes the id of a change, or none for the next one.
	"changes.undo": func(s *session, _ context.Context, req protocol.Request) { s.afterAll(req, s.daemon.engine.Undo) },
	"changes.redo": func(s *session, _ context.Context, req protocol.Request) { s.afterAll(req, s.daemon.engine.Redo) },
	"changes.keep": func(s *session, _ context.Context, req protocol.Request) {
		s.change(req, func() (metric.Done, error) { return s.daemon.engine.Keep(req.Key) })
	},
}

func (s *session) handle(ctx context.Context, req protocol.Request) {
	do, ok := operations[req.Op]
	if !ok {
		s.refuse(req, metric.Misasked(errors.New("atmosd has no such operation: "+req.Op)))
		return
	}
	do(s, ctx, req)
}

// watch sends the client each reading of these metrics from now on, and no longer those it watched before.
func (s *session) watch(_ context.Context, req protocol.Request) {
	// Take the new set before releasing the old one, so what is in both keeps its place.
	next, err := s.daemon.engine.Watch(req.Names, func(r metric.Reading) {
		s.send(protocol.Event{Event: "metric", Result: r})
	})
	if err != nil {
		s.refuse(req, err)
		return
	}
	s.unwatch()
	s.unwatch = next
	s.send(protocol.OK(req.ID, map[string]any{"watching": len(req.Names)}))
}
