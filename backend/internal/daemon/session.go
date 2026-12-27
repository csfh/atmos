package daemon

import (
	"bufio"
	"context"
	"net"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/wire"
)

const (
	// backlog is how many messages a client may fall behind before it is dropped.
	backlog = 64
	// written is how long the last messages have to reach the clients before atmosd ends.
	written = time.Second
)

// session is one connected client.
type session struct {
	daemon *Daemon
	conn   net.Conn
	out    chan []byte
	// unwatch releases what the client watches. Only the session's reader touches it.
	unwatch func()
	open    open
	// asked is closed once all that the client has asked for and that can be undone is over. It is the reader's, too.
	asked <-chan struct{}
	// turned is closed once all is over that it had undone or made again.
	turned <-chan struct{}
}

// write sends what is queued until ctx ends, and then what was queued by then.
func (s *session) write(ctx context.Context) {
	for {
		select {
		case message := <-s.out:
			if _, err := s.conn.Write(message); err != nil {
				return
			}
		case <-ctx.Done():
			for len(s.out) > 0 {
				if _, err := s.conn.Write(<-s.out); err != nil {
					return
				}
			}
			return
		}
	}
}

// send queues a message. It never blocks: a client that has stopped reading is hung up on, so it
// can't hold up the others.
func (s *session) send(v any) {
	message, err := wire.Encode(v)
	if err != nil {
		s.conn.Close()
		return
	}
	select {
	case s.out <- message:
	default:
		s.conn.Close()
	}
}

func (d *Daemon) serve(ctx context.Context, conn net.Conn) {
	ctx, stop := context.WithCancel(ctx)
	s := &session{daemon: d, conn: conn, out: make(chan []byte, backlog), unwatch: func() {}}
	none := make(chan struct{})
	close(none)
	s.asked, s.turned = none, none
	context.AfterFunc(ctx, func() {
		_ = conn.SetReadDeadline(time.Now())
		_ = conn.SetWriteDeadline(time.Now().Add(written))
	})
	done := make(chan struct{})
	go func() {
		defer close(done)
		defer stop()
		s.write(ctx)
	}()
	defer func() { <-done; conn.Close() }()
	defer stop()
	defer func() { s.unwatch(); s.open.close() }()
	d.mu.Lock()
	d.sessions[s] = struct{}{}
	d.mu.Unlock()
	defer func() {
		d.windows.forget(s)
		d.mu.Lock()
		defer d.mu.Unlock()
		delete(d.sessions, s)
	}()

	s.send(protocol.Event{Event: "hello", Result: map[string]any{
		"version":   protocol.Version,
		"catalogue": metric.Fingerprint(d.Metrics),
		"replaced":  peerReplaced(conn),
	}})
	in := bufio.NewReader(conn)
	for {
		body, err := wire.Read(in)
		if err != nil {
			return
		}
		var req protocol.Request
		if err := wire.Decode(body, &req); err != nil {
			s.send(protocol.Err(nil, "bad_request", "unreadable: "+err.Error()))
			continue
		}
		req.Value = wire.Plain(req.Value)
		s.handle(ctx, req)
	}
}

func (d *Daemon) broadcast(event string) {
	d.mu.Lock()
	defer d.mu.Unlock()
	for s := range d.sessions {
		s.send(protocol.Event{Event: event})
	}
}
