package main

import (
	"fmt"
	"os"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/metrics"
)

// followOlder goes on from what an older Atmos left: it takes over what its window kept, and brings up to date what it
// wrote for Hyprland. Only the running atmosd does so, before anybody can ask it for something. Without it everything
// else works all the same.
func followOlder(on machine) {
	h := metric.NewHost(on.root, time.Now())
	if err := metrics.TakeOver(h); err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: what an older window kept:", err)
	}
	said, err := metrics.Mend(h)
	if err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: what an older Atmos wrote:", err)
	} else if said != "" {
		fmt.Fprintln(os.Stderr, "atmosd:", said)
	}
}
