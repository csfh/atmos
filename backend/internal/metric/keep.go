package metric

import (
	"encoding/json"
	"fmt"
	"time"
)

// Keep is a Timeseries' pruning strategy. There is no default: the zero Keep is refused.
type Keep struct {
	set                       bool
	step, raw, bucket, rolled time.Duration
	changes                   int
}

// LatestOnly keeps the current value and no history.
func LatestOnly() Keep { return Keep{set: true} }

// Record keeps one value per step, averaged over it, for as long as keep.
func Record(step, keep time.Duration) Keep { return Keep{set: true, step: step, raw: keep} }

// ThenAverage replaces values that Record is done with by one average per bucket, with its
// minimum and maximum, until they are keep old.
func (k Keep) ThenAverage(bucket, keep time.Duration) Keep {
	k.bucket, k.rolled = bucket, keep
	return k
}

// Changes is the pruning strategy of a Toggle, Choice or Level: how many past changes to keep.
// Zero is refused, so leaving it out is an error; write NoHistory to keep none.
type Changes int

const NoHistory Changes = -1

func (c Changes) keep() Keep {
	switch {
	case c == NoHistory:
		return LatestOnly()
	case c > 0:
		return Keep{set: true, changes: int(c)}
	}
	return Keep{}
}

// recorded is whether the metric has a history, and so is read in the background.
func (k Keep) recorded() bool { return k.step > 0 || k.changes > 0 }

// Span is how far back a Timeseries' history goes.
func (k Keep) Span() time.Duration { return max(k.raw, k.rolled) }

func (k Keep) check(every time.Duration) error {
	switch {
	case !k.set:
		return fmt.Errorf("no pruning strategy")
	case k.changes > 0 || k == LatestOnly():
		return nil
	case k.step <= 0 || k.raw < k.step:
		return fmt.Errorf("Record needs a step, and must keep at least one")
	case k.step < every:
		return fmt.Errorf("records every %v but only reads every %v", k.step, every)
	case k.bucket == 0 && k.rolled == 0:
		return nil
	case k.bucket <= k.step:
		return fmt.Errorf("averages over %v, which is no longer than one step", k.bucket)
	case k.rolled <= k.raw:
		return fmt.Errorf("averages expire before the raw values they replace")
	}
	return nil
}

func (k Keep) MarshalJSON() ([]byte, error) {
	switch {
	case k.changes > 0:
		return json.Marshal(map[string]int{"changes": k.changes})
	case k.step == 0:
		return []byte(`"latest"`), nil
	}
	out := map[string]float64{"stepSec": k.step.Seconds(), "rawSec": k.raw.Seconds()}
	if k.bucket > 0 {
		out["averageSec"], out["averagesKeptSec"] = k.bucket.Seconds(), k.rolled.Seconds()
	}
	return json.Marshal(out)
}
