package metric

import (
	"context"
	"errors"
	"slices"
	"sync"
	"testing"
	"testing/synctest"
	"time"
)

func TestADutyFollowsItsSettings(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		var mu sync.Mutex
		times := 1.0
		setting := Level{
			Name: "test.times", Unit: Seconds, Max: 100, On: Every(time.Second), Keep: NoHistory,
			Read:  func(*Host) (float64, error) { mu.Lock(); defer mu.Unlock(); return times, nil },
			Write: func(_ *Host, v float64) error { mu.Lock(); defer mu.Unlock(); times = v; return nil },
		}
		m := setting.metric()
		e := NewEngine([]Metric{m}, "", nil)
		ctx, stop := context.WithCancel(t.Context())
		go e.Run(ctx)
		var did []string
		note := func(s string) { mu.Lock(); defer mu.Unlock(); did = append(did, s) }
		ended := make(chan struct{})
		go func() {
			defer close(ended)
			e.DoDuties(ctx, []Duty{{Name: "test.duty", Follows: []string{"test.times"}, Run: func(ctx context.Context, h *Host) error {
				mu.Lock()
				now := times
				mu.Unlock()
				note("start")
				if now == 3 {
					return errors.New("it didn't work")
				}
				<-ctx.Done()
				note("stop")
				return nil
			}}})
		}()
		time.Sleep(10 * time.Second)
		if err := put(e, "test.times", 2.0); err != nil {
			t.Fatal(err)
		}
		time.Sleep(10 * time.Second)
		if err := put(e, "test.times", 3.0); err != nil {
			t.Fatal(err)
		}
		time.Sleep(tryAgain + 10*time.Second) // so it is tried twice
		stop()
		<-ended
		want := []string{"start", "stop", "start", "stop", "start", "start"}
		if !slices.Equal(did, want) {
			t.Errorf("did %q, not %q", did, want)
		}
	})
}
