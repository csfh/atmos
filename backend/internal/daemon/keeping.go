package daemon

import (
	"context"
	"errors"
	"fmt"
	"os"
	"time"
)

const (
	// saveEvery and pruneEvery trade what a crash loses against writing to disk.
	saveEvery  = 5 * time.Minute
	pruneEvery = time.Hour
)

// keepHistory saves and prunes. Closing the store saves the rest.
func (d *Daemon) keepHistory(ctx context.Context) {
	if d.Store == nil {
		return
	}
	complain := func(err error) {
		if err != nil {
			fmt.Fprintln(os.Stderr, "atmosd: history:", err)
		}
	}
	complain(d.Store.Prune(time.Now()))
	save, prune := time.NewTicker(saveEvery), time.NewTicker(pruneEvery)
	defer save.Stop()
	defer prune.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-save.C:
			complain(d.engine.Save())
		case <-prune.C:
			complain(errors.Join(d.engine.Save(), d.Store.Prune(time.Now())))
		}
	}
}
