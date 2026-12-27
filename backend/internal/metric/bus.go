package metric

import (
	"context"
	"errors"
	"fmt"
	"io/fs"
	"strings"
	"sync"

	"github.com/godbus/dbus/v5"
)

// bus is the connection to the system bus. It is opened on first use, and again after a loss.
type bus struct {
	// changed is called when a service signals, starts, stops or can't be heard any more.
	changed func(Service)

	mu       sync.Mutex
	conn     *dbus.Conn
	followed map[Service]bool
	owners   map[string]Service // a signal names its sender's connection, not its service
}

func newBus(changed func(Service)) *bus { return &bus{changed: changed} }

func (b *bus) open() (*dbus.Conn, error) {
	if b.conn != nil && b.conn.Connected() {
		return b.conn, nil
	}
	ctx, cancel := context.WithTimeout(context.Background(), askWithin)
	defer cancel()
	conn, err := dial(ctx)
	if err != nil {
		return nil, fmt.Errorf("the system bus did not answer: %v", err) // not %w: a missing socket is no missing setting
	}
	b.conn, b.followed, b.owners = conn, map[Service]bool{}, map[string]Service{}
	signals := make(chan *dbus.Signal, 256)
	conn.Signal(signals)
	go b.listen(conn, signals)
	return conn, nil
}

// dial stops waiting when ctx ends, which godbus itself does not do while it says hello.
func dial(ctx context.Context) (*dbus.Conn, error) {
	type result struct {
		conn *dbus.Conn
		err  error
	}
	done := make(chan result, 1)
	go func() {
		conn, err := dbus.ConnectSystemBus()
		if ctx.Err() != nil && err == nil {
			conn.Close()
		}
		done <- result{conn, err}
	}()
	select {
	case r := <-done:
		return r.conn, r.err
	case <-ctx.Done():
		return nil, errors.New("no answer")
	}
}

// follow asks for the service's signals. It must come before reading, or a change between the two
// would be missed.
func (b *bus) follow(s Service) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	conn, err := b.open()
	if err != nil {
		return err
	}
	if b.followed[s] {
		return nil
	}
	ctx, cancel := context.WithTimeout(context.Background(), askWithin)
	defer cancel()
	if err := conn.AddMatchSignalContext(ctx, dbus.WithMatchSender("org.freedesktop.DBus"),
		dbus.WithMatchMember("NameOwnerChanged"), dbus.WithMatchArg(0, string(s))); err != nil {
		return s.silent()
	}
	if err := conn.AddMatchSignalContext(ctx, dbus.WithMatchSender(string(s))); err != nil {
		return s.silent()
	}
	var owner string
	if conn.BusObject().CallWithContext(ctx, "org.freedesktop.DBus.GetNameOwner", 0, string(s)).Store(&owner) == nil {
		b.owners[owner] = s
	}
	b.followed[s] = true
	return nil
}

func (b *bus) listen(conn *dbus.Conn, signals chan *dbus.Signal) {
	for signal := range signals {
		b.mu.Lock()
		service := b.owners[signal.Sender]
		if signal.Name == "org.freedesktop.DBus.NameOwnerChanged" && len(signal.Body) == 3 {
			name, _ := signal.Body[0].(string)
			before, _ := signal.Body[1].(string)
			after, _ := signal.Body[2].(string)
			service = Service(name)
			delete(b.owners, before)
			if after != "" && b.followed[service] {
				b.owners[after] = service
			}
		}
		b.mu.Unlock()
		if service != "" {
			b.changed(service)
		}
	}
	// The connection is gone. Reading again reports that, or opens the next one.
	conn.Close()
	b.mu.Lock()
	lost := b.followed
	if b.conn == conn {
		b.conn, b.followed, b.owners = nil, nil, nil
	}
	b.mu.Unlock()
	for service := range lost {
		b.changed(service)
	}
}

func (b *bus) call(s Service, path, method string, into any, args ...any) error {
	b.mu.Lock()
	conn, err := b.open()
	b.mu.Unlock()
	if err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(context.Background(), askWithin)
	defer cancel()
	// Looking at a page must not start a service the machine keeps stopped.
	err = conn.Object(string(s), dbus.ObjectPath(path)).CallWithContext(ctx, method, dbus.FlagNoAutoStart, args...).Store(into)
	if problem, ok := errors.AsType[dbus.Error](err); ok {
		switch strings.TrimPrefix(problem.Name, "org.freedesktop.DBus.Error.") {
		case "ServiceUnknown", "NameHasNoOwner":
			return s.gone()
		case "UnknownObject":
			return Absent(s.called() + " has nothing about this")
		case "AccessDenied":
			return fmt.Errorf("%s: %w", s.called(), fs.ErrPermission)
		}
	}
	switch {
	case err == nil:
		return nil
	case ctx.Err() != nil, errors.Is(err, dbus.ErrClosed):
		return s.silent()
	}
	return fmt.Errorf("%s: %w", s.called(), err)
}
