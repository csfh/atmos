package daemon

import (
	"context"
	"errors"
	"strconv"
	"sync"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// One window is enough. Whoever is about to open one asks with window.open whether there is one already, which then
// gets what this one was wanted for. With none, the asker is the open one from then on, until it hangs up.

// patience is how long the open window has to show itself. One that hangs is of no use to anybody.
const patience = 2 * time.Second

// windows are the open ones, by the desktop and the build that they are of: one from before an update would show old
// pages.
type windows struct {
	mu   sync.Mutex
	open map[string]*session
	// calls are those that a window hasn't come for yet.
	calls map[string]call
	last  int
}

type call struct {
	to *session
	// came gets whether the window came, once that is known. It has room for it, so nobody waits to say so.
	came chan bool
}

// call has the open window come with what it is wanted for, and says whether it did. If there is none that does, or if
// nothing is wanted, s is the open window. Another may have opened while one was waited for, and is asked next.
func (w *windows) call(s *session, of string, wanted any) bool {
	for {
		id, came := w.want(s, of, wanted)
		if came == nil {
			return false
		}
		late := time.AfterFunc(patience, func() { w.giveUp(id, of) })
		shown := <-came
		late.Stop()
		if shown {
			return true
		}
	}
}

// want tells the open window what it is wanted for. The channel gets whether it came. Without one there is nothing to
// wait for, and s is the open window.
func (w *windows) want(s *session, of string, wanted any) (string, chan bool) {
	w.mu.Lock()
	defer w.mu.Unlock()
	there := w.open[of]
	if there == nil || wanted == nil {
		w.open[of] = s
		return "", nil
	}
	w.last++
	id, came := strconv.Itoa(w.last), make(chan bool, 1)
	w.calls[id] = call{there, came}
	there.send(protocol.Event{Event: "called", Result: map[string]any{"call": id, "wanted": wanted}})
	return id, came
}

// giveUp ends the wait for a window that hangs, which is no longer the open one. It can have come just now.
func (w *windows) giveUp(id, of string) {
	w.mu.Lock()
	defer w.mu.Unlock()
	if call, ok := w.calls[id]; ok {
		if w.open[of] == call.to {
			delete(w.open, of)
		}
		w.end(id, false)
	}
}

// came notes that a window is there for a call.
func (w *windows) came(id string) error {
	w.mu.Lock()
	defer w.mu.Unlock()
	if _, ok := w.calls[id]; !ok {
		return errors.New("nobody waits for that any more")
	}
	w.end(id, true)
	return nil
}

// end tells whoever waits for a call how it went. The caller holds mu.
func (w *windows) end(id string, came bool) {
	w.calls[id].came <- came
	delete(w.calls, id)
}

// forget notes that a window is gone, which nobody needs to wait for then.
func (w *windows) forget(s *session) {
	w.mu.Lock()
	defer w.mu.Unlock()
	for of, open := range w.open {
		if open == s {
			delete(w.open, of)
		}
	}
	for id, call := range w.calls {
		if call.to == s {
			w.end(id, false)
		}
	}
}

func (s *session) openWindow(_ context.Context, req protocol.Request) {
	if req.Key == "" {
		s.refuse(req, metric.Misasked(errors.New("window.open takes as its key which windows it goes with")))
		return
	}
	s.later(req, func() (any, error) {
		return map[string]any{"shown": s.daemon.windows.call(s, req.Key, req.Value)}, nil
	})
}
