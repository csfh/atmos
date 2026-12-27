// Package daemon serves metrics to every Atmos window over one Unix socket, so all of them share
// one set of readings, and keeps collecting history when there is no window. Package wire has the form
// of what they send each other.
//
// Changes to the machine go through it too, so every window sees them and one that turns out badly
// is taken back even when the window that made it is gone.
package daemon

import (
	"bufio"
	"context"
	"errors"
	"fmt"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"sync"
	"syscall"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/wire"
)

var (
	// ErrRunning means another atmosd already serves the socket.
	ErrRunning = errors.New("atmosd is already running")
	// ErrRestart means that atmosd is to start again: a client asked for it, or another build took its place on disk.
	ErrRestart = errors.New("atmosd is to start again")
)

const (
	// backlog is how many messages a client may fall behind before it is dropped.
	backlog = 64
	// pulse is how often clients hear that atmosd is alive, and how often it looks whether it
	// has been replaced or its socket is gone.
	pulse = 5 * time.Second
	// written is how long the last messages have to reach the clients before atmosd ends.
	written = time.Second
	// saveEvery and pruneEvery trade what a crash loses against writing to disk.
	saveEvery  = 5 * time.Minute
	pruneEvery = time.Hour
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

// SocketPath is where windows look.
func SocketPath() (string, error) {
	dir := os.Getenv("XDG_RUNTIME_DIR")
	if dir == "" {
		return "", errors.New("XDG_RUNTIME_DIR is not set")
	}
	return filepath.Join(dir, "atmos", "atmosd.sock"), nil
}

// Lock makes this the only atmosd on socket until the file is closed. Take it before opening the
// history, which only one atmosd should write.
func Lock(socket string) (*os.File, error) {
	if err := os.MkdirAll(filepath.Dir(socket), 0o700); err != nil {
		return nil, err
	}
	lock, err := os.OpenFile(socket+".lock", os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		return nil, err
	}
	if err := syscall.Flock(int(lock.Fd()), syscall.LOCK_EX|syscall.LOCK_NB); err != nil {
		lock.Close()
		if errors.Is(err, syscall.EWOULDBLOCK) {
			return nil, ErrRunning
		}
		return nil, fmt.Errorf("lock %s: %w", lock.Name(), err)
	}
	return lock, nil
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

// watchOver ends a daemon that nobody could reach or that should be a newer one. As long as it is neither, clients
// hear that it is there, and so does systemd once the engine answers: one that hangs is started again.
func (d *Daemon) watchOver(ctx context.Context, stop context.CancelCauseFunc, ln *net.UnixListener, socket string) {
	program, _ := os.Stat(d.Program)
	own, _ := os.Lstat(socket)
	every := d.Pulse
	if every == 0 {
		every = pulse
	}
	tick := time.NewTicker(every)
	defer tick.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-tick.C:
		}
		if now, err := os.Lstat(socket); err != nil || !os.SameFile(own, now) {
			ln.SetUnlinkOnClose(false) // what is there now is somebody else's
			stop(nil)
			return
		}
		if program != nil && replaced(d.Program, program) {
			d.restart()
			return
		}
		d.broadcast("alive")
		d.engine.Answers()
		tellSystemd()
	}
}

// restart ends Run, for its caller to begin anew. Clients know that atmosd will be right back.
func (d *Daemon) restart() {
	d.broadcast("restarting")
	d.stop(ErrRestart)
}

// replaced is whether another build that works has taken the program's place.
func replaced(path string, was os.FileInfo) bool {
	now, err := os.Stat(path)
	if err != nil || os.SameFile(was, now) && was.ModTime().Equal(now.ModTime()) {
		return false
	}
	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	return exec.CommandContext(ctx, path, "version").Run() == nil
}

func (d *Daemon) broadcast(event string) {
	d.mu.Lock()
	defer d.mu.Unlock()
	for s := range d.sessions {
		s.send(protocol.Event{Event: event})
	}
}

// session is one connected client.
type session struct {
	daemon *Daemon
	conn   net.Conn
	out    chan []byte
	// unwatch releases what the client watches. Only the session's reader touches it.
	unwatch func()
	// asked is closed once all that the client has asked for and that can be undone is over. It is the reader's, too.
	asked <-chan struct{}
	// turned is closed once all is over that it had undone or made again.
	turned <-chan struct{}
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
	defer func() { s.unwatch() }()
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
