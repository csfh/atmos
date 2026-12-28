package main

import (
	"context"
	"errors"
	"fmt"
	"os"
	"os/signal"
	"syscall"

	"github.com/csfh/atmos/backend/internal/daemon"
	"github.com/csfh/atmos/backend/internal/metric"
)

// runDaemon serves metrics until it is told to stop. Told to restart, or when a new build takes its place on disk, it
// becomes what is there, so nobody else has to start it.
func runDaemon(on machine, socket, state string) error {
	socket, err := socketAt(socket)
	if err != nil {
		return err
	}
	program, err := os.Executable()
	if err != nil {
		return err
	}
	lock, err := daemon.Lock(socket)
	if err != nil {
		return err
	}
	defer lock.Close()
	followOlder(on)
	d := &daemon.Daemon{
		Metrics: on.metrics(), Duties: metric.Duties(), Root: on.root, Program: program,
	}
	if state != "" {
		// Live readings don't need the history, so they go on without it.
		if d.Store, err = metric.OpenStore(state, d.Metrics); err != nil {
			fmt.Fprintln(os.Stderr, "atmosd: no history:", err)
			d.Store = metric.Unopened(err)
		}
	}
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	err = d.Run(ctx, socket)
	if errors.Is(err, daemon.ErrRestart) {
		return syscall.Exec(program, os.Args, os.Environ()) // which also lets go of the lock
	}
	return err
}
