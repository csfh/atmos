package metrics

import (
	"context"
	"fmt"
	"slices"
	"sync/atomic"
	"testing"
	"testing/synctest"
	"time"
)

// room is a desktop that notes what is done to it, and when.
type room struct {
	began      time.Time
	kept, self atomic.Bool
	did        []string
}

func (r *room) note(what string) {
	r.did = append(r.did, fmt.Sprintf("%s %s", time.Since(r.began).Round(time.Second), what))
}

func (r *room) keptAwake() bool { return r.kept.Load() }

func (r *room) selfMade() bool { return r.self.Load() }

func (r *room) darken() { r.note("dim") }

func (r *room) brighten() { r.note("bright") }

func (r *room) sleep() { r.note("sleep") }

func TestAwayDimsAndSuspendsOnlyWhenNobodyIsThere(t *testing.T) {
	const minute = time.Minute
	for name, c := range map[string]struct {
		away
		after func(r *room, quiet chan<- bool)
		want  []string
	}{
		"both, and somebody comes back": {away{2 * minute, 10 * minute}, func(_ *room, quiet chan<- bool) {
			quiet <- true // which is told after five seconds
			time.Sleep(3 * minute)
			quiet <- false
			time.Sleep(20 * minute)
		}, []string{"1m55s dim", "3m0s bright"}},
		"it sleeps, and again when it wakes up alone": {away{2 * minute, 10 * minute}, func(_ *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(21 * minute)
			quiet <- false
		}, []string{"1m55s dim", "9m55s sleep", "19m55s sleep", "21m0s bright"}},
		"short breaks don't add up": {away{suspend: minute}, func(_ *room, quiet chan<- bool) {
			for range 5 {
				quiet <- true
				time.Sleep(50 * time.Second)
				quiet <- false
				time.Sleep(10 * time.Second)
			}
		}, nil},
		"a film counts as somebody": {away{minute, 3 * minute}, func(r *room, quiet chan<- bool) {
			r.kept.Store(true)
			quiet <- true
			time.Sleep(4*minute + 50*time.Second)
			r.kept.Store(false) // last asked at 4m30s
			time.Sleep(4*minute + 10*time.Second)
			quiet <- false
		}, []string{"5m30s dim", "7m30s sleep", "9m0s bright"}},
		"the screensaver is not somebody": {away{dim: minute, suspend: 5 * minute}, func(r *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(2 * minute)
			r.self.Store(true)
			quiet <- false
			time.Sleep(5 * time.Second)
			quiet <- true
			r.self.Store(false)
			time.Sleep(2 * minute)
			quiet <- false
		}, []string{"55s dim", "4m5s bright"}},
		"somebody comes just as it starts": {away{dim: minute}, func(r *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(2 * minute)
			r.self.Store(true)
			quiet <- false
			time.Sleep(minute)
		}, []string{"55s dim", "2m7s bright"}},
		"it ends while dimmed": {away{dim: minute}, func(_ *room, quiet chan<- bool) {
			quiet <- true
			time.Sleep(2 * minute)
		}, []string{"55s dim", "2m0s bright"}},
	} {
		t.Run(name, func(t *testing.T) {
			synctest.Test(t, func(t *testing.T) {
				ctx, stop := context.WithCancel(t.Context())
				r := &room{began: time.Now()}
				quiet := make(chan bool)
				ended := make(chan struct{})
				go func() { defer close(ended); c.run(ctx, quiet, r) }()
				c.after(r, quiet)
				synctest.Wait()
				stop()
				<-ended
				if !slices.Equal(r.did, c.want) {
					t.Errorf("did %q, not %q", r.did, c.want)
				}
			})
		})
	}
}
