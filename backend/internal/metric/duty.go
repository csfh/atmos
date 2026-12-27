package metric

import (
	"context"
	"errors"
	"fmt"
	"maps"
	"os"
	"reflect"
	"slices"
	"sync"
	"time"
)

// Duty is something atmosd does by itself, such as dimming the screen when nobody is there. Run
// goes on until ctx ends, and is started anew whenever a setting in Follows changes. It returns
// early when the settings ask for nothing; after an error it is tried again.
type Duty struct {
	Name    string
	Follows []string
	Run     func(ctx context.Context, h *Host) error
}

// tryAgain is how long a duty that failed rests.
const tryAgain = 30 * time.Second

var duties = map[string]Duty{}

// Attend adds a duty. It panics on a bad one, so atmosd can't start with it.
func Attend(d Duty) {
	var err error
	switch _, taken := duties[d.Name]; {
	case taken:
		err = errors.New("added twice")
	case !validName.MatchString(d.Name):
		err = errors.New("a name is lower-case words joined by dots, such as idle.away")
	case len(d.Follows) == 0 || d.Run == nil:
		err = errors.New("it needs settings to follow and something to run")
	}
	if err != nil {
		panic(fmt.Errorf("duty %q: %w", d.Name, err))
	}
	duties[d.Name] = d
}

// Duties returns the duties by name.
func Duties() []Duty {
	var out []Duty
	for _, name := range slices.Sorted(maps.Keys(duties)) {
		out = append(out, duties[name])
	}
	return out
}

// DoDuties does them all until ctx ends, and returns when each has ended.
func (e *Engine) DoDuties(ctx context.Context, all []Duty) {
	var running sync.WaitGroup
	for _, d := range all {
		running.Go(func() {
			if err := e.doDuty(ctx, d); err != nil {
				fmt.Fprintf(os.Stderr, "atmosd: %s: %v\n", d.Name, err)
			}
		})
	}
	running.Wait()
}

func (e *Engine) doDuty(ctx context.Context, d Duty) error {
	var mu sync.Mutex
	last := map[string]Reading{}
	news := make(chan struct{}, 1)
	cancel, err := e.Watch(d.Follows, func(r Reading) {
		mu.Lock()
		defer mu.Unlock()
		// Until all are known there is nothing to go by, and a reading that failed changes nothing.
		if r.State == Pending || r.State == Stale {
			return
		}
		if was, known := last[r.Name]; known && reflect.DeepEqual(was.Values, r.Values) {
			return
		}
		last[r.Name] = r
		if len(last) == len(d.Follows) {
			select {
			case news <- struct{}{}:
			default:
			}
		}
	})
	if err != nil {
		return err
	}
	defer cancel()

	stop := func() {}
	defer func() { stop() }()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-news:
			stop()
			stop = e.keepAt(ctx, d)
		}
	}
}

// keepAt runs a duty until stop, which waits for its end.
func (e *Engine) keepAt(ctx context.Context, d Duty) (stop func()) {
	ctx, cancel := context.WithCancel(ctx)
	ended := make(chan struct{})
	go func() {
		defer close(ended)
		var said string
		for {
			h := e.host(time.Now())
			h.until = ctx
			err := protect(func() error { return d.Run(ctx, h) })
			if err == nil || ctx.Err() != nil {
				return
			}
			if err.Error() != said { // once is enough
				said = err.Error()
				fmt.Fprintf(os.Stderr, "atmosd: %s: %v\n", d.Name, err)
			}
			select {
			case <-ctx.Done():
				return
			case <-time.After(tryAgain):
			}
		}
	}()
	return func() { cancel(); <-ended }
}
