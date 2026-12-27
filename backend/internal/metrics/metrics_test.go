package metrics

import (
	"encoding/json"
	"flag"
	"fmt"
	"maps"
	"os"
	"os/exec"
	"reflect"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rustgen"
)

var update = flag.Bool("update", false, "write what the metrics give to expected.json, to be looked through")

// machine is a made-up laptop with the files of rounds laid over each other.
func machine(t *testing.T, rounds ...string) string {
	root := t.TempDir()
	for _, round := range rounds {
		if out, err := exec.Command("cp", "-a", "testdata/"+round+"/.", root).CombinedOutput(); err != nil {
			t.Fatalf("%v: %s", err, out)
		}
	}
	return root
}

type expectation struct {
	Reason  string          `json:"reason,omitempty"`
	Values  metric.Values   `json:"values,omitempty"`
	Rows    []metric.Row    `json:"rows,omitempty"`
	Options []metric.Option `json:"options,omitempty"`
}

// Every metric is read from testdata/before, then a second later with testdata/after on top, and
// must give what expected.json says.
func TestEveryMetricReadsItsFixture(t *testing.T) {
	data, err := os.ReadFile("testdata/expected.json")
	if err != nil {
		t.Fatal(err)
	}
	var expected map[string]expectation
	if err := json.Unmarshal(data, &expected); err != nil {
		t.Fatal(err)
	}
	now := time.UnixMilli(1_800_000_000_000)
	before, after := metric.NewHost(machine(t, "before"), now), metric.NewHost(machine(t, "before", "after"), now.Add(time.Second))
	got := map[string]expectation{}
	for _, m := range metric.All() {
		r, err := m.Replay(before, after)
		if err != nil && r.State != metric.Unavailable {
			t.Errorf("%s: %v", m.Name, err)
		}
		// Through JSON, so that both sides have the same types.
		text, _ := json.Marshal(expectation{r.Reason, r.Values, r.Rows, r.Options})
		var e expectation
		_ = json.Unmarshal(text, &e)
		got[m.Name] = e
		want, ok := expected[m.Name]
		switch {
		case *update:
		case !ok:
			t.Errorf("%s has no fixture: add its files to testdata and run the test with -update", m.Name)
		case !reflect.DeepEqual(e, want):
			t.Errorf("%s: got %+v, want %+v", m.Name, e, want)
		}
		delete(expected, m.Name)
	}
	if *update {
		names := slices.Sorted(maps.Keys(got))
		out := []byte("{\n")
		for i, name := range names {
			value, _ := json.Marshal(got[name])
			out = fmt.Appendf(out, "  %q: %s", name, value)
			if i < len(names)-1 {
				out = append(out, ',')
			}
			out = append(out, '\n')
		}
		if err := os.WriteFile("testdata/expected.json", append(out, "}\n"...), 0o644); err != nil {
			t.Fatal(err)
		}
		return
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
	if string(got) != rustgen.Source(metric.All(), metric.Actions()) {
		t.Error("crates/metrics/src/generated.rs is out of date: run `just build`")
	}
}
