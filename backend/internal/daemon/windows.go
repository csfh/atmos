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
	calls map[string]chan struct{}
	last  int
}

// call has the open window come with what it is wanted for, and says whether it did. If not, or if nothing is wanted,
// s takes its place.
func (w *windows) call(s *session, of string, wanted any) bool {
	id, came := w.want(s, of, wanted)
	if came == nil {
		return false
	}
	select {
	case <-came:
	case <-time.After(patience):
	}
	w.mu.Lock()
	defer w.mu.Unlock()
	// It can have come just as the time was over.
	_, missed := w.calls[id]
	if missed {
		delete(w.calls, id)
		w.open[of] = s
	}
	return !missed
}

// want tells the open window what it is wanted for. The channel is closed once it has come. Without one there is nothing
// to wait for, and s is the open window.
func (w *windows) want(s *session, of string, wanted any) (string, chan struct{}) {
	w.mu.Lock()
	defer w.mu.Unlock()
	there := w.open[of]
	if there == nil || wanted == nil {
		w.open[of] = s
		return "", nil
	}
	w.last++
	id, came := strconv.Itoa(w.last), make(chan struct{})
	w.calls[id] = came
	there.send(protocol.Event{Event: "called", Result: map[string]any{"call": id, "wanted": wanted}})
	return id, came
}

// came notes that a window is there for a call.
func (w *windows) came(id string) error {
	w.mu.Lock()
	defer w.mu.Unlock()
	came, ok := w.calls[id]
	if !ok {
		return errors.New("nobody waits for that any more")
	}
	delete(w.calls, id)
	close(came)
	return nil
}

func (w *windows) forget(s *session) {
	w.mu.Lock()
	defer w.mu.Unlock()
	for of, open := range w.open {
		if open == s {
			delete(w.open, of)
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
