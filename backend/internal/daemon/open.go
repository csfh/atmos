package daemon

import (
	"context"
	"errors"
	"sync/atomic"
	"time"

	"github.com/csfh/atmos/backend/internal/live"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/view"
)

// open is what a client shows, and is told of whenever it changes. The session's reader opens and closes these, and
// whatever has made a change tells of it.
type open struct {
	page  atomic.Pointer[live.Page]
	frame atomic.Pointer[live.Frame]
}

// tell has the client know of what is new before anything else is said.
func (o *open) tell() {
	if page := o.page.Load(); page != nil {
		page.Tell()
	}
	if frame := o.frame.Load(); frame != nil {
		frame.Tell()
	}
}

func (o *open) close() {
	if page := o.page.Swap(nil); page != nil {
		page.Close()
	}
	if frame := o.frame.Swap(nil); frame != nil {
		frame.Close()
	}
}

// machine is what is known of the machine for the names of apps and the like. Without a window that isn't much.
func (o *open) machine() machine.Machine {
	if frame := o.frame.Load(); frame != nil {
		return frame.Machine()
	}
	return machine.Machine{}
}

// home is the folder that paths are written from with a tilde.
func (d *Daemon) home() string { return metric.NewHost(d.Root, time.Now()).Home("") }

func pageNamed(slug string) (pages.Page, error) {
	page, ok := pages.Named(slug)
	if !ok {
		return page, metric.Misasked(errors.New("there is no page " + slug))
	}
	return page, nil
}

// openPage sends the client all of a page, and then what is new about it, in place of the one that it had open. Without
// a name it only closes that.
func (s *session) openPage(_ context.Context, req protocol.Request) {
	var next *live.Page
	if req.Key != "" {
		page, err := pageNamed(req.Key)
		if err == nil {
			next, err = live.Open(s.daemon.engine, page, s.daemon.home(), func(u view.Update) {
				s.send(protocol.Event{Event: "page", Result: u})
			})
		}
		if err != nil {
			s.refuse(req, err)
			return
		}
	}
	// The next one is open before this is closed, so that what is on both is still known.
	if had := s.open.page.Swap(next); had != nil {
		had.Close()
	}
	s.send(protocol.OK(req.ID, nil))
}

// openFrame sends the client what is around its pages, and again whenever that changes.
func (s *session) openFrame(_ context.Context, req protocol.Request) {
	next, err := live.Around(s.daemon.engine, s.daemon.home(), func(f view.Frame) {
		s.send(protocol.Event{Event: "frame", Result: f})
	})
	if err != nil {
		s.refuse(req, err)
		return
	}
	if had := s.open.frame.Swap(next); had != nil {
		had.Close()
	}
	s.send(protocol.OK(req.ID, nil))
}

// showPage answers with a page as it is now, once each of its readings had time to come.
func (s *session) showPage(ctx context.Context, req protocol.Request) {
	page, err := pageNamed(req.Key)
	if err != nil {
		s.refuse(req, err)
		return
	}
	s.later(req, func() (any, error) {
		ctx, cancel := context.WithTimeout(ctx, answerWithin)
		defer cancel()
		readings, err := s.daemon.engine.Get(ctx, page.Metrics())
		if err != nil {
			return nil, err
		}
		now := machine.Machine{Home: s.daemon.home(), Readings: map[string]metric.Reading{}}
		for _, r := range readings {
			now.Readings[r.Name] = r
		}
		return page.Show(now), nil
	})
}
