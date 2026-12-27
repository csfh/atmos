// Package idle asks the compositor when nobody is using the computer.
package idle

import (
	"context"
	"errors"
	"fmt"
	"net"
	"time"
)

const (
	notifier     = "ext_idle_notifier_v1"
	notification = 6 // the id of ours, after the five below
)

// The objects of this connection. A client numbers its own, from 2 and without gaps.
const (
	display uint32 = iota + 1
	registry
	asked
	seat
	notifiers
)

// Watch connects to the Wayland socket and calls changed with true once there was no input for
// after, and with false at the next input. A program that keeps the screen on, such as a video
// player, counts as input. It returns when ctx ends or the compositor goes.
func Watch(ctx context.Context, socket string, after time.Duration, changed func(idle bool)) error {
	var dial net.Dialer
	conn, err := dial.DialContext(ctx, "unix", socket)
	if err != nil {
		return err
	}
	defer conn.Close()
	defer context.AfterFunc(ctx, func() { conn.Close() })()

	c := client{conn}
	if err := errors.Join(c.send(display, 1, registry), c.send(display, 0, asked)); err != nil {
		return err
	}
	found := map[string]uint32{}
	for {
		object, event, body, err := c.next()
		if ctx.Err() != nil {
			return nil
		}
		if err != nil {
			return err
		}
		switch {
		case object == display && event == 0:
			body.number()
			body.number()
			return fmt.Errorf("the compositor said: %s", body.text())
		case object == registry && event == 0:
			name := body.number()
			if kind := body.text(); found[kind] == 0 {
				found[kind] = name
			}
		case object == asked:
			// Everything there is has been told.
			if err := c.ask(found, after); err != nil {
				return err
			}
		case object == notification:
			changed(event == 0)
		}
	}
}
