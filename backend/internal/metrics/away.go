package metrics

import (
	"context"
	"strings"
	"time"

	"github.com/csfh/atmos/backend/internal/idle"
	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Attend(Duty{Name: "idle.away", Follows: []string{"idle.dim", "idle.suspend"}, Run: watchForAway})
}

const (
	// quietFor is after how long without input the compositor says so. The times count from the
	// last input, so none can be shorter.
	quietFor = 5 * time.Second
	// askAgain is how often to ask whether a program or the user keeps the computer awake. That
	// counts as somebody being there, or it would suspend right when a film ends.
	askAgain = 30 * time.Second
	// dimTo is how bright a dimmed screen is, in percent.
	dimTo = 10
)

func watchForAway(ctx context.Context, h *Host) error {
	d := &desk{h: h}
	d.recover()
	var times [2]time.Duration
	for i, name := range []string{"idle.dim", "idle.suspend"} {
		if v, err := h.Value(name); err == nil {
			times[i] = time.Duration(v.(float64)) * time.Second
		}
	}
	if times == [2]time.Duration{} {
		return nil
	}
	quiet := make(chan bool)
	gone := make(chan error, 1)
	ctx, stop := context.WithCancel(ctx)
	defer stop()
	go func() {
		defer stop()
		gone <- idle.Watch(ctx, compositor(h), quietFor, func(is bool) {
			select {
			case quiet <- is:
			case <-ctx.Done():
			}
		})
	}()
	away{dim: times[0], suspend: times[1]}.run(ctx, quiet, d)
	stop()
	return <-gone
}

func compositor(h *Host) string {
	set := map[string]string{}
	for _, line := range h.Environment() {
		name, value, _ := strings.Cut(line, "=")
		set[name] = value
	}
	if strings.HasPrefix(set["WAYLAND_DISPLAY"], "/") {
		return set["WAYLAND_DISPLAY"]
	}
	return set["XDG_RUNTIME_DIR"] + "/" + set["WAYLAND_DISPLAY"]
}
