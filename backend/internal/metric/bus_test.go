package metric

import (
	"bufio"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"reflect"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/godbus/dbus/v5"
	"github.com/godbus/dbus/v5/prop"
)

// privateBus runs a bus of the test's own and points ConnectSystemBus at it.
func privateBus(t *testing.T) (address string, restart func()) {
	t.Helper()
	dir, err := os.MkdirTemp("", "bus")
	if err != nil {
		t.Fatal(err)
	}
	address = "unix:path=" + dir + "/s"
	var running *exec.Cmd
	stop := func() {
		_ = running.Process.Kill()
		_ = running.Wait()
	}
	start := func() {
		running = exec.Command("dbus-daemon", "--session", "--nofork", "--print-address", "--address="+address)
		out, err := running.StdoutPipe()
		if err != nil {
			t.Fatal(err)
		}
		if err := running.Start(); err != nil {
			t.Skip("no dbus-daemon: ", err)
		}
		if line, err := bufio.NewReader(out).ReadString('\n'); err != nil || !strings.HasPrefix(line, "unix:") {
			t.Fatalf("dbus-daemon said %q, %v", line, err)
		}
	}
	start()
	t.Cleanup(func() { stop(); os.RemoveAll(dir) })
	t.Setenv("DBUS_SYSTEM_BUS_ADDRESS", address)
	return address, func() { stop(); os.Remove(dir + "/s"); start() }
}

const tester = Service("org.example.Tester")

type service struct {
	*dbus.Conn
	*prop.Properties
}

func serve(t *testing.T, address, mode string) service {
	t.Helper()
	conn, err := dbus.Connect(address)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { conn.Close() })
	p, err := prop.Export(conn, "/it", prop.Map{string(tester): {
		"Mode":  {Value: mode, Emit: prop.EmitTrue},
		"Count": {Value: uint32(0), Emit: prop.EmitTrue},
	}})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := conn.RequestName(string(tester), 0); err != nil {
		t.Fatal(err)
	}
	return service{conn, p}
}

func TestAServiceIsFollowedThroughItsLife(t *testing.T) {
	address, restart := privateBus(t)
	var reads atomic.Int64
	e := engine(t, 5*time.Second, Choice{Name: "a.mode", On: tester, Options: []string{"slow", "fast"}, Keep: 1,
		Read: func(h *Host) (string, error) {
			reads.Add(1)
			return Property[string](h, tester, "/it", "org.example.Tester.Mode")
		}}.metric())
	readings := make(chan Reading, 1000)
	if _, err := e.Watch([]string{"a.mode"}, func(r Reading) { readings <- r }); err != nil {
		t.Fatal(err)
	}
	if r := until(t, readings, Unavailable); r.Reason != "org.example.Tester is not running" {
		t.Fatalf("got %+v", r)
	}
	is := func(want string) {
		t.Helper()
		for {
			if r := until(t, readings, OK); r.Values[""] == want {
				return
			}
		}
	}
	s := serve(t, address, "slow")
	is("slow")
	s.SetMust(string(tester), "Mode", "fast")
	is("fast")

	// A service that never stops signalling is read a few times a second, and its end is seen.
	before := reads.Load()
	for i := range 300 {
		s.SetMust(string(tester), "Count", uint32(i))
		time.Sleep(3 * time.Millisecond)
	}
	s.SetMust(string(tester), "Mode", "slow")
	is("slow")
	if n := reads.Load() - before; n > 10 {
		t.Errorf("read %d times in a second of signals", n)
	}

	// An option nobody declared is refused, not shown.
	s.SetMust(string(tester), "Mode", "sideways")
	if r := until(t, readings, Stale); r.Values[""] != "slow" || !strings.Contains(r.Reason, "sideways") {
		t.Fatalf("got %+v", r)
	}
	s.Close()
	for r := until(t, readings, Stale); !strings.Contains(r.Reason, "not running"); {
		r = until(t, readings, Stale)
	}
	serve(t, address, "fast")
	is("fast")

	// The bus itself goes away and comes back.
	restart()
	until(t, readings, Stale)
	serve(t, address, "slow")
	deadline := time.After(3 * retry)
	for {
		select {
		case r := <-readings:
			if r.State == OK && r.Values[""] == "slow" {
				return
			}
		case <-deadline:
			t.Fatal("never read again after the bus came back")
		}
	}
}

// What the bus gives has to look like what the fixtures give, or only the tests work.
func TestPlainValue(t *testing.T) {
	for _, c := range []struct{ from, want any }{
		{[]string{"spare", "readonly"}, []any{"spare", "readonly"}},
		{[]string{}, []any{}},
		{uint16(311), 311.0},
		{dbus.ObjectPath("/a"), "/a"},
		{true, true},
	} {
		if got := plainValue(c.from); !reflect.DeepEqual(got, c.want) {
			t.Errorf("%#v became %#v", c.from, got)
		}
	}
}

// stuck takes a question and never answers it.
type stuck struct{ done chan struct{} }

func (s stuck) Get(string, string) (dbus.Variant, *dbus.Error) {
	<-s.done
	return dbus.Variant{}, nil
}

// The name of a service on the bus is an address. People are told what it is for.
func TestAServiceIsToldByWhatItIsFor(t *testing.T) {
	address, _ := privateBus(t)
	b := newBus(func(Service) {})
	ask := func(s Service) error {
		var v dbus.Variant
		return b.call(s, "/it", "org.freedesktop.DBus.Properties.Get", &v, "a", "b")
	}
	folders := unitFolders
	defer func() { unitFolders = folders }()
	unitFolders = []string{t.TempDir()}
	if err := ask("org.bluez"); err == nil || err.Error() != "the Bluetooth service is not installed" {
		t.Errorf("one that isn't installed: %v", err)
	}
	if err := os.WriteFile(unitFolders[0]+"/bluetooth.service", nil, 0o600); err != nil {
		t.Fatal(err)
	}
	err := ask("org.bluez")
	if err == nil || err.Error() != "the Bluetooth service is not running" || Code(err) != string(Unavailable) {
		t.Errorf("one that isn't there: %v", err)
	}

	conn, err := dbus.Connect(address)
	if err != nil {
		t.Fatal(err)
	}
	defer conn.Close()
	done := make(chan struct{})
	defer close(done)
	if err := conn.Export(stuck{done}, "/it", "org.freedesktop.DBus.Properties"); err != nil {
		t.Fatal(err)
	}
	if _, err := conn.RequestName("org.freedesktop.UPower", 0); err != nil {
		t.Fatal(err)
	}
	if err := ask("org.freedesktop.UPower"); err == nil || err.Error() != "the battery service did not answer" {
		t.Errorf("one that hangs: %v", err)
	}
}

// What isn't there has a name for programs, and what would help, besides the reason that people read.
func TestAReadingSaysWhatWouldMendIt(t *testing.T) {
	start := Back("services.start", Args{"name": "bluetooth.service", "user": false})
	for _, c := range []struct {
		err   error
		lacks string
		mend  *Step
	}{
		{Lacks("battery"), "battery", nil},
		{Absent("this machine can't sleep"), "", nil},
		{fmt.Errorf("the radio: %w", Service("org.bluez").stopped()), "the Bluetooth service", start},
		{Service("org.example.Unknown").stopped(), "", nil},
		{errors.New("it broke"), "", nil},
	} {
		got := after(Reading{Name: "a.b", Lacks: "what was missing before", Mend: start}, time.Now(), outcome{err: c.err})
		if got.Lacks != c.lacks || !reflect.DeepEqual(got.Mend, c.mend) || got.Reason != c.err.Error() {
			t.Errorf("%v: lacks %q, mend %v, %q", c.err, got.Lacks, got.Mend, got.Reason)
		}
	}
	if ok := after(Reading{Lacks: "battery", Mend: start}, time.Now(), outcome{}); ok.Lacks != "" || ok.Mend != nil {
		t.Errorf("what is there lacks %q", ok.Lacks)
	}
}
