package machinetest

import (
	"flag"
	"fmt"
	"maps"
	"os"
	"slices"
	"strings"
	"testing"
)

var update = flag.Bool("update", false, "write what is shown now to testdata")

// Same fails unless a file has just these texts, each below its name. With -update it writes them there instead, for the
// difference to be read.
func Same(t *testing.T, file string, shown map[string]string) {
	t.Helper()
	if *update {
		var out strings.Builder
		for _, name := range slices.Sorted(maps.Keys(shown)) {
			out.WriteString("== " + name + "\n" + shown[name])
		}
		if err := os.WriteFile(file, []byte(out.String()), 0o644); err != nil {
			t.Fatal(err)
		}
		return
	}
	text, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	had := map[string]string{}
	for _, part := range strings.Split("\n"+string(text), "\n== ")[1:] {
		name, said, _ := strings.Cut(part, "\n")
		had[name] = strings.TrimRight(said, "\n")
	}
	for _, name := range slices.Sorted(maps.Keys(shown)) {
		if now := strings.TrimRight(shown[name], "\n"); now != had[name] {
			t.Errorf("%s\n%s", name, difference(had[name], now))
		}
		delete(had, name)
	}
	if len(had) > 0 {
		t.Errorf("not shown any more: %v", slices.Sorted(maps.Keys(had)))
	}
}

// difference is the first lines that aren't the same.
func difference(want, got string) string {
	a, b := strings.Split(want, "\n"), strings.Split(got, "\n")
	line := func(of []string, i int) string { return strings.Join(of[min(i, len(of)):min(i+3, len(of))], "\n    ") }
	for i := range max(len(a), len(b)) {
		if i >= len(a) || i >= len(b) || a[i] != b[i] {
			return fmt.Sprintf("  line %d, want\n    %s\n  got\n    %s", i+1, line(a, i), line(b, i))
		}
	}
	return ""
}
