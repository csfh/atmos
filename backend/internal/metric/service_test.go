package metric

import (
	"errors"
	"fmt"
	"os"
	"reflect"
	"testing"
	"time"

	"github.com/godbus/dbus/v5"
)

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
