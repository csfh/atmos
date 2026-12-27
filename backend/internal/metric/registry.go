package metric

import (
	"crypto/sha256"
	"fmt"
	"sort"
)

var registered = map[string]Metric{}

// Register adds a definition. It panics on a bad one, so atmosd can't start with it.
func Register(d Definition) {
	m := d.metric()
	if err := validate(m); err != nil {
		panic(err)
	}
	if _, taken := registered[m.Name]; taken {
		panic(fmt.Errorf("metric %q: registered twice", m.Name))
	}
	registered[m.Name] = m
}

// All returns the registered metrics by name.
func All() []Metric {
	out := make([]Metric, 0, len(registered))
	for _, m := range registered {
		out = append(out, m)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Name < out[j].Name })
	return out
}

// Fingerprint identifies what the window was generated from, so it can tell when the atmosd it
// reached was built from other definitions.
func Fingerprint(all []Metric) string {
	h := sha256.New()
	fmt.Fprintln(h, "wire 4")
	for _, m := range all {
		fmt.Fprintln(h, m.Name, m.Kind, m.Unit, m.Beat(), m.Options, m.Min, m.Max, m.Step, m.Columns, m.Write != nil, m.Trial, m.Keep.Span(), m.Without, m.Folder)
		if m.Usual != nil {
			fmt.Fprintln(h, *m.Usual)
		}
	}
	for _, a := range Actions() {
		fmt.Fprintln(h, a.Name, a.Takes)
	}
	return fmt.Sprintf("%x", h.Sum(nil)[:6])
}

// New is the metric of one definition, for a test that needs it without registering it.
func New(d Definition) Metric { return d.metric() }

// Named is the registered metric of this name, if there is one.
func Named(name string) (Metric, bool) { m, ok := registered[name]; return m, ok }
