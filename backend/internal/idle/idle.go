// Package idle asks the compositor when nobody is using the computer.
package idle

import (
	"context"
	"encoding/binary"
	"errors"
	"fmt"
	"io"
	"net"
	"time"
)

const (
	notifier     = "ext_idle_notifier_v1"
	notification = 6 // the id of ours, after the five below
	longest      = 1 << 16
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

type client struct{ conn net.Conn }

// ask has the compositor tell when there was no input for so long. What it has is found by kind.
func (c client) ask(found map[string]uint32, after time.Duration) error {
	if found["wl_seat"] == 0 || found[notifier] == 0 {
		return errors.New("the compositor doesn't tell when it is idle")
	}
	return errors.Join(
		c.send(registry, 0, found["wl_seat"], "wl_seat", uint32(1), seat),
		c.send(registry, 0, found[notifier], notifier, uint32(1), notifiers),
		c.send(notifiers, 1, uint32(notification), uint32(after.Milliseconds()), seat),
	)
}

// send writes a request: who it is to, its size and number, and what goes with it.
func (c client) send(object uint32, request uint16, with ...any) error {
	out := make([]byte, 8)
	for _, v := range with {
		switch v := v.(type) {
		case uint32:
			out = binary.NativeEndian.AppendUint32(out, v)
		case string:
			out = binary.NativeEndian.AppendUint32(out, uint32(len(v)+1))
			out = append(append(out, v...), 0)
			for len(out)%4 != 0 {
				out = append(out, 0)
			}
		}
	}
	binary.NativeEndian.PutUint32(out, object)
	binary.NativeEndian.PutUint32(out[4:], uint32(len(out))<<16|uint32(request))
	_, err := c.conn.Write(out)
	return err
}

func (c client) next() (object uint32, event uint16, with *body, err error) {
	var head [8]byte
	if _, err := io.ReadFull(c.conn, head[:]); err != nil {
		return 0, 0, nil, err
	}
	what := binary.NativeEndian.Uint32(head[4:])
	size := what >> 16
	if size < 8 || size > longest {
		return 0, 0, nil, fmt.Errorf("the compositor sent a message of %d bytes", size)
	}
	rest := make([]byte, size-8)
	_, err = io.ReadFull(c.conn, rest)
	return binary.NativeEndian.Uint32(head[:]), uint16(what), &body{rest}, err
}

// body is what goes with an event. What is missing reads as nothing.
type body struct{ left []byte }

func (b *body) number() uint32 {
	if len(b.left) < 4 {
		b.left = nil
		return 0
	}
	v := binary.NativeEndian.Uint32(b.left)
	b.left = b.left[4:]
	return v
}

func (b *body) text() string {
	size := int(b.number())
	if size < 1 || size > len(b.left) {
		b.left = nil
		return ""
	}
	v := string(b.left[:size-1])
	b.left = b.left[min((size+3)/4*4, len(b.left)):]
	return v
}
