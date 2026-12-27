// Package daemon serves metrics to every Atmos window over one Unix socket, so all of them share
// one set of readings, and keeps collecting history when there is no window. Package wire has the form
// of what they send each other.
//
// Changes to the machine go through it too, so every window sees them and one that turns out badly
// is taken back even when the window that made it is gone.
package daemon

import (
	"context"
	"errors"
	"net"
	"os"
	"sync"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Daemon serves the metrics and actions on the socket, and records what they were.
type Daemon struct {
	Metrics []metric.Metric
	// Duties is what it does by itself. None under a test root.
	Duties []metric.Duty
	Root   string
	// State is a directory for what only the window needs, or "" to keep nothing.
	State string
	// Store is the history, or nil for none. Run closes it.
	Store *metric.Store
	// Program is the running executable. When another takes its place, Run ends with
	// ErrRestart. Empty for no check.
	Program string
	// Pulse replaces the usual one in tests.
	Pulse time.Duration

	engine   *metric.Engine
	stop     context.CancelCauseFunc
	mu       sync.Mutex
	sessions map[*session]struct{}
	changing sync.WaitGroup
	windows  windows
}

// Run serves socket until ctx ends, the socket is taken away or the program is replaced. It
// doesn't end for want of windows. The caller holds the Lock.
func (d *Daemon) Run(ctx context.Context, socket string) (err error) {
	defer func() { err = errors.Join(err, d.Store.Close()) }()
	// Whoever holds the lock owns the socket, so a file left by a crash is safe to remove.
	if err := os.Remove(socket); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	ln, err := net.ListenUnix("unix", &net.UnixAddr{Name: socket, Net: "unix"})
	if err != nil {
		return err
	}
	if err := os.Chmod(socket, 0o600); err != nil {
		ln.Close()
		return err
	}

	ctx, stop := context.WithCancelCause(ctx)
	var running sync.WaitGroup
	d.engine = metric.NewEngine(d.Metrics, d.Root, d.Store)
	// First every session ends, then the changes they asked for, and then those still on trial go
	// back.
	defer func() {
		running.Wait()
		d.changing.Wait()
		d.engine.EndTrials()
	}()
	defer stop(nil)
	context.AfterFunc(ctx, func() { ln.Close() })
	d.sessions, d.stop = map[*session]struct{}{}, stop
	d.windows.open, d.windows.calls = map[string]*session{}, map[string]call{}
	running.Go(func() { d.engine.Run(ctx) })
	running.Go(func() { d.keepHistory(ctx) })
	if d.Root == "" {
		running.Go(func() { d.engine.DoDuties(ctx, d.Duties) })
	}
	running.Go(func() { d.watchOver(ctx, stop, ln, socket) })
	for {
		conn, err := ln.Accept()
		if err != nil {
			if ctx.Err() == nil {
				return err
			}
			if cause := context.Cause(ctx); errors.Is(cause, ErrRestart) {
				return cause
			}
			return nil
		}
		running.Go(func() { d.serve(ctx, conn) })
	}
}
