package daemon

import (
	"context"
	"errors"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

const (
	// answerWithin is how long metrics.get waits for a first reading.
	answerWithin = 5 * time.Second
	// usualPoints is how many metrics.history has of a span if it isn't told, and mostPoints how many at most.
	usualPoints, mostPoints = 300, 2000
)

// operations is everything that a client can ask for. Each is called by the session's reader, so what takes a while
// is for later or change.
var operations = map[string]func(*session, context.Context, protocol.Request){
	"version": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, protocol.Version))
	},
	"daemon.stop": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, nil))
		time.AfterFunc(written, func() { s.daemon.stop(nil) })
	},
	"daemon.restart": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, nil))
		go s.daemon.restart()
	},

	"metrics.list": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, metric.Catalogue(s.daemon.Metrics)))
	},
	"metrics.get": func(s *session, ctx context.Context, req protocol.Request) {
		s.later(req, func() (any, error) {
			ctx, cancel := context.WithTimeout(ctx, answerWithin)
			defer cancel()
			readings, err := s.daemon.engine.Get(ctx, req.Names)
			return map[string]any{"readings": readings}, misasked(err)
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

	"pictures.get": func(s *session, _ context.Context, req protocol.Request) {
		s.later(req, func() (any, error) {
			known, ok := req.Value.(map[string]any)
			if !ok {
				return nil, misasked(errors.New("pictures.get takes the version that is known of each file, or an empty one"))
			}
			return map[string]any{"pictures": pictures(s.daemon.Root, known)}, nil
		})
	},

	"window.open": (*session).openWindow,
	// The window that was called is there. Its key is the call.
	"window.came": func(s *session, _ context.Context, req protocol.Request) {
		s.answer(req, nil, misasked(s.daemon.windows.came(req.Key)))
	},
	"window.last": func(s *session, _ context.Context, req protocol.Request) {
		s.send(protocol.OK(req.ID, map[string]any{"window": s.daemon.lastWindow()}))
	},
	"window.keep": func(s *session, _ context.Context, req protocol.Request) {
		text, ok := req.Value.(string)
		if !ok {
			s.refuse(req, misasked(errors.New("window.keep takes a text")))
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
			s.refuse(req, misasked(errors.New("actions.run takes its arguments by name")))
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
		s.refuse(req, misasked(errors.New("atmosd has no such operation: "+req.Op)))
		return
	}
	do(s, ctx, req)
}

// misasked is what is wrong with a request, and not with the machine.
func misasked(err error) error {
	if err == nil {
		return nil
	}
	return badRequest{err}
}

type badRequest struct{ error }

func (s *session) refuse(req protocol.Request, err error) {
	code, bad := metric.Code(err), badRequest{}
	if errors.As(err, &bad) {
		code = "bad_request"
	}
	answer := protocol.Err(req.ID, code, metric.Why(err))
	answer.Error.About = metric.Subject(err)
	s.send(answer)
}

func (s *session) answer(req protocol.Request, result any, err error) {
	if err != nil {
		s.refuse(req, err)
		return
	}
	s.send(protocol.OK(req.ID, result))
}

// later answers what takes a while to read, and lets the client ask for more meanwhile.
func (s *session) later(req protocol.Request, read func() (any, error)) {
	go func() {
		result, err := read()
		s.answer(req, result, err)
	}()
}

// change answers once a change to the machine has worked or failed. It goes on when the client
// leaves meanwhile, and Run waits for it, so nothing is left half done.
func (s *session) change(req protocol.Request, do func() (metric.Done, error)) {
	s.daemon.changing.Go(func() {
		done, err := do()
		s.answer(req, done, err)
	})
}

// inTurn is change for what is remembered. What the client had undone before is undone first: that may be the same
// setting. Changes don't wait for each other.
func (s *session) inTurn(req protocol.Request, do func() (metric.Done, error)) {
	s.once(s.turned, req, do)
}

// afterAll undoes or redoes a change, once all is over that the client asked for earlier: what is to be undone may
// still be under way.
func (s *session) afterAll(req protocol.Request, do func(id string) (metric.Done, error)) {
	s.once(s.asked, req, func() (metric.Done, error) { return do(req.Key) })
	s.turned = s.asked
}

// once is change that begins when `first` is closed. s.asked is then closed when this is over, and all before it.
func (s *session) once(first <-chan struct{}, req protocol.Request, do func() (metric.Done, error)) {
	before, over := s.asked, make(chan struct{})
	s.asked = over
	s.change(req, func() (metric.Done, error) {
		defer s.daemon.changing.Go(func() { <-before; close(over) })
		<-first
		return do()
	})
}

// watch sends the client each reading of these metrics from now on, and no longer those it watched before.
func (s *session) watch(_ context.Context, req protocol.Request) {
	// Take the new set before releasing the old one, so what is in both keeps its place.
	next, err := s.daemon.engine.Watch(req.Names, func(r metric.Reading) {
		s.send(protocol.Event{Event: "metric", Result: r})
	})
	if err != nil {
		s.refuse(req, misasked(err))
		return
	}
	s.unwatch()
	s.unwatch = next
	s.send(protocol.OK(req.ID, map[string]any{"watching": len(req.Names)}))
}

func (d *Daemon) history(req protocol.Request) (any, error) {
	if len(req.Names) != 1 {
		return nil, misasked(errors.New("metrics.history takes one name"))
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
