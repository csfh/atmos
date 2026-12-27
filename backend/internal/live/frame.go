package live

import (
	"reflect"
	"sync"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// Frame is what is around the pages of a window that is open.
type Frame struct {
	*feed
	send func(view.Frame)

	telling sync.Mutex
	sent    *view.Frame
}

// Around sends what is around the pages, and again whenever any of it is another way, until it is closed.
func Around(engine *metric.Engine, home string, send func(view.Frame)) (*Frame, error) {
	f := &Frame{send: send}
	f.telling.Lock()
	feed, err := follow(engine, pages.Around, home, f.Tell)
	f.feed = feed
	f.telling.Unlock()
	if err != nil {
		return nil, err
	}
	f.Tell()
	return f, nil
}

// Close ends it. What is being sent may still arrive.
func (f *Frame) Close() { f.stop() }

// Tell sends it at once if it is another way.
func (f *Frame) Tell() {
	f.telling.Lock()
	defer f.telling.Unlock()
	now := pages.Frame(f.machine())
	if f.sent == nil || !reflect.DeepEqual(now, *f.sent) {
		f.sent = &now
		f.send(now)
	}
}

// Machine is what is known of the machine for the names of apps and the like.
func (f *Frame) Machine() machine.Machine { return f.machine() }
