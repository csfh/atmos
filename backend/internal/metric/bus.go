package metric

import (
	"context"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"

	"github.com/godbus/dbus/v5"
)

// Objects is what a service exports: values by object path, interface and property. Numbers of
// every D-Bus type are float64.
type Objects map[string]map[string]map[string]any

// Objects returns everything a service with an ObjectManager exports.
func (h *Host) Objects(s Service) (Objects, error) { return h.ObjectsAt(s, "/") }

// ObjectsAt is Objects for a service whose manager is not at the root.
func (h *Host) ObjectsAt(s Service, manager string) (Objects, error) {
	return ask(h, "objects "+string(s), func() (Objects, error) {
		if h.root != "" {
			return h.fixture(s)
		}
		var found map[dbus.ObjectPath]map[string]map[string]dbus.Variant
		if err := h.bus.call(s, manager, "org.freedesktop.DBus.ObjectManager.GetManagedObjects", &found); err != nil {
			return nil, err
		}
		out := Objects{}
		for path, interfaces := range found {
			out[string(path)] = map[string]map[string]any{}
			for name, properties := range interfaces {
				plain := map[string]any{}
				for key, v := range properties {
					plain[key] = plainValue(v.Value())
				}
				out[string(path)][name] = plain
			}
		}
		return out, nil
	})
}

// Property returns one property, named with its interface: org.bluez.Adapter1.Powered.
func Property[T float64 | bool | string](h *Host, s Service, path, name string) (T, error) {
	return ask(h, "property "+string(s)+path+" "+name, func() (T, error) {
		var zero T
		i := strings.LastIndexByte(name, '.')
		if i < 0 {
			return zero, fmt.Errorf("%s has no interface", name)
		}
		var v any
		if h.root != "" {
			objects, err := h.fixture(s)
			if err != nil {
				return zero, err
			}
			v = objects[path][name[:i]][name[i+1:]]
		} else {
			var found dbus.Variant
			if err := h.bus.call(s, path, "org.freedesktop.DBus.Properties.Get", &found, name[:i], name[i+1:]); err != nil {
				return zero, err
			}
			v = plainValue(found.Value())
		}
		out, ok := v.(T)
		if !ok {
			return zero, fmt.Errorf("%s is %T, not %T", name, v, zero)
		}
		return out, nil
	})
}

// plainValue is v as it would be out of JSON, which is what fixtures are.
func plainValue(v any) any {
	if words, ok := v.([]string); ok {
		all := make([]any, len(words))
		for i, word := range words {
			all[i] = word
		}
		return all
	}
	r := reflect.ValueOf(v)
	switch {
	case !r.IsValid():
		return nil
	case r.CanInt():
		return float64(r.Int())
	case r.CanUint():
		return float64(r.Uint())
	case r.CanFloat():
		return r.Float()
	case r.Kind() == reflect.String:
		return r.String()
	}
	return v
}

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

// services are what people know those of the system as, whose names on the bus are addresses, and their units.
var services = map[Service]struct{ called, unit string }{
	"org.bluez":                            {"the Bluetooth service", "bluetooth.service"},
	"org.freedesktop.NetworkManager":       {"NetworkManager", "NetworkManager.service"},
	"org.freedesktop.UDisks2":              {"the disk service", "udisks2.service"},
	"org.freedesktop.UPower":               {"the battery service", "upower.service"},
	"org.freedesktop.UPower.PowerProfiles": {"the power profile service", "power-profiles-daemon.service"},
}

// unitFolders are where the units of the system are.
var unitFolders = []string{"/etc/systemd/system", "/usr/lib/systemd/system"}

func (s Service) called() string {
	if known, ok := services[s]; ok {
		return known.called
	}
	return string(s)
}

// gone is why nobody answers for a service.
func (s Service) gone() error {
	known, ok := services[s]
	there := func(folder string) bool {
		_, err := os.Stat(filepath.Join(folder, known.unit))
		return err == nil
	}
	if ok && !slices.ContainsFunc(unitFolders, there) {
		return Mendable(known.called, known.called+" is not installed", nil)
	}
	return s.stopped()
}

// stopped is that a service isn't running, and what starts it, if its unit is known.
func (s Service) stopped() error {
	why := s.called() + " is not running"
	if known, ok := services[s]; ok {
		return Mendable(known.called, why, Back("services.start", Args{"name": known.unit, "user": false}))
	}
	return Absent(why)
}

func (s Service) silent() error { return errors.New(s.called() + " did not answer") }
