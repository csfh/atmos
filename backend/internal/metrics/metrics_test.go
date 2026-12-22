package metrics

import (
	"encoding/json"
	"os"
	"reflect"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rustgen"
)

// Every metric is read from testdata/before, then a second later from testdata/after, and must
// give what expected.json says.
func TestEveryMetricReadsItsFixture(t *testing.T) {
	data, err := os.ReadFile("testdata/expected.json")
	if err != nil {
		t.Fatal(err)
	}
	var expected map[string]struct {
		Values metric.Values
		Rows   []metric.Row
	}
	if err := json.Unmarshal(data, &expected); err != nil {
		t.Fatal(err)
	}
	now := time.Now()
	before, after := metric.NewHost("testdata/before", now), metric.NewHost("testdata/after", now.Add(time.Second))
	after.SetCollecting(func() (bool, error) { return true, nil })
	before.SetCollecting(func() (bool, error) { return true, nil })
	for _, m := range metric.All() {
		want, ok := expected[m.Name]
		if !ok {
			t.Errorf("%s has no fixture: add its files to testdata and its values to expected.json", m.Name)
			continue
		}
		delete(expected, m.Name)
		got, err := m.Replay(before, after)
		if err != nil {
			t.Errorf("%s: %v", m.Name, err)
			continue
		}
		if !reflect.DeepEqual(got.Values, want.Values) || !reflect.DeepEqual(got.Rows, want.Rows) {
			t.Errorf("%s: got %v %v, want %v %v", m.Name, got.Values, got.Rows, want.Values, want.Rows)
		}
	}
	for name := range expected {
		t.Errorf("expected.json has %s, which is not registered", name)
	}
}

func TestTheRustSideIsUpToDate(t *testing.T) {
	got, err := os.ReadFile("../../" + rustgen.Path)
	if err != nil {
		t.Fatal(err)
	}
	if string(got) != rustgen.Source(metric.All()) {
		t.Error("src/metrics/generated.rs is out of date: run `just build`")
	}
}

func TestAMalformedStatIsAnError(t *testing.T) {
	for _, stat := range []string{"", "intr 1\n", "cpu 1 2 3\n", "cpu 1 2 3 4 5 6 7 x\n"} {
		dir := t.TempDir()
		if err := os.MkdirAll(dir+"/proc", 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(dir+"/proc/stat", []byte(stat), 0o600); err != nil {
			t.Fatal(err)
		}
		if got, err := cpuTimes(metric.NewHost(dir, time.Now())); err == nil {
			t.Errorf("%q gave %v", stat, got)
		}
	}
}

func TestAMachineWithoutBluetoothSaysSo(t *testing.T) {
	dir := t.TempDir()
	if err := os.MkdirAll(dir+"/dbus", 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(dir+"/dbus/org.bluez.json", []byte(`{"/org/bluez": {}}`), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, m := range metric.All() {
		if m.Name == "bluetooth.powered" {
			if r, _ := m.Replay(metric.NewHost(dir, time.Now())); r.State != metric.Unavailable || r.Reason != "no Bluetooth adapter" {
				t.Errorf("got %+v", r)
			}
		}
	}
}
