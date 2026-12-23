package idle

import (
	"context"
	"encoding/binary"
	"net"
	"path/filepath"
	"slices"
	"testing"
	"time"
)

// compositor is the other end: it tells what it has, checks what it is asked for, and then says
// what a test wants it to.
func compositor(t *testing.T, has []string, then func(client)) string {
	t.Helper()
	path := filepath.Join(t.TempDir(), "wayland")
	ln, err := net.Listen("unix", path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { ln.Close() })
	go func() {
		conn, err := ln.Accept()
		if err != nil {
			return
		}
		defer conn.Close()
		c := client{conn}
		_, _, _, _ = c.next() // get_registry
		_, _, _, _ = c.next() // sync
		for i, kind := range has {
			_ = c.send(registry, 0, uint32(i+10), kind, uint32(1))
		}
		_ = c.send(asked, 0, uint32(0))
		then(c)
	}()
	return path
}

func TestIdleAndBackAreTold(t *testing.T) {
	asked := make(chan [3]uint32, 1)
	socket := compositor(t, []string{"wl_output", "wl_seat", notifier}, func(c client) {
		for range 2 {
			_, _, _, _ = c.next() // the binds
		}
		_, _, b, _ := c.next()
		asked <- [3]uint32{b.number(), b.number(), b.number()}
		_ = c.send(seat, 0, uint32(3)) // of no interest
		_ = c.send(notification, 0)
		_ = c.send(notification, 1)
	})
	var got []bool
	if err := Watch(t.Context(), socket, 5*time.Second, func(idle bool) { got = append(got, idle) }); err == nil {
		t.Error("a compositor that goes should be an error, so that it is tried again")
	}
	if want := [3]uint32{notification, 5000, seat}; <-asked != want {
		t.Errorf("asked for the wrong thing, not %v", want)
	}
	if !slices.Equal(got, []bool{true, false}) {
		t.Errorf("told %v", got)
	}
}

func TestACompositorWithoutItSaysSo(t *testing.T) {
	socket := compositor(t, []string{"wl_seat"}, func(client) {})
	if err := Watch(t.Context(), socket, time.Second, nil); err == nil {
		t.Error("no error")
	}
}

func TestItEndsWhenAsked(t *testing.T) {
	ctx, stop := context.WithCancel(t.Context())
	socket := compositor(t, []string{"wl_seat", notifier}, func(c client) {
		stop()
		_, _, _, _ = c.next()
		_, _, _, _ = c.next()
		_, _, _, _ = c.next()
		_, _, _, _ = c.next()
	})
	if err := Watch(ctx, socket, time.Second, nil); err != nil {
		t.Error(err)
	}
}

func TestAShortMessageIsNotReadPast(t *testing.T) {
	b := &body{binary.NativeEndian.AppendUint32(nil, 400)}
	if b.text() != "" || b.number() != 0 || b.text() != "" {
		t.Error("read something that isn't there")
	}
}
