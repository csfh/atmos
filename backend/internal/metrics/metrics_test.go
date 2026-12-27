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
)

var update = flag.Bool("update", false, "write what the metrics give to expected.json, to be looked through")

// No test runs a program of this machine, unless it says so.
func TestMain(m *testing.M) {
	metric.OnlyPrograms("/nonexistent")
	os.Exit(m.Run())
}

// realPrograms has this test run those of this machine. They only get files that it has made.
func realPrograms(t *testing.T) {
	t.Helper()
	t.Cleanup(metric.OnlyPrograms("/usr/bin:/usr/share/omarchy/bin"))
}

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
	Lacks   string          `json:"lacks,omitempty"`
	Mend    *metric.Step    `json:"mend,omitempty"`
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
		text, _ := json.Marshal(expectation{r.Reason, r.Lacks, r.Mend, r.Values, r.Rows, r.Options})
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
