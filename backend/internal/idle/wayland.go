package idle

import (
	"encoding/binary"
	"errors"
	"fmt"
	"io"
	"net"
	"time"
)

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

const longest = 1 << 16
