package metric

import (
	"errors"
	"fmt"
	"time"
)

// settleWithin is how long the machine may take to say that it has changed.
const settleWithin = 5 * time.Second

// errOther is told beside the setting, which shows its value.
var errOther = errors.New("it changed to a different value than the one you chose")

// settle reads until the machine has the value. Many things take a moment.
func (e *Engine) settle(m Metric, want any) (sample, error) {
	deadline := time.Now().Add(e.settleFor)
	for pause := 10 * time.Millisecond; ; pause = min(2*pause, 400*time.Millisecond) {
		now, err := e.read(m)
		if err == nil && m.same(want, now.values[""]) {
			return now, nil
		}
		if time.Now().Add(pause).After(deadline) {
			if err != nil {
				return now, fmt.Errorf("it was changed, but checking the new value failed: %w", err)
			}
			return now, errOther
		}
		time.Sleep(pause)
	}
}
