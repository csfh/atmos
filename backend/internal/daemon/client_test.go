package daemon

import (
	"strings"
	"testing"
	"time"
)

// event reads on until there is one of this name.
func (c *client) event(t *testing.T, name string) map[string]any {
	t.Helper()
	// atmosd goes on to say that it is alive, so there is always something to read.
	for begun := time.Now(); time.Since(begun) < 10*time.Second; {
		if m := c.next(t); m["event"] == name {
			result, _ := m["result"].(map[string]any)
			return result
		}
	}
	t.Fatalf("never heard of %q", name)
	return nil
}

// shown reads on until it is said whether the open window came.
func (c *client) shown(t *testing.T) bool {
	t.Helper()
	for {
		if m := c.next(t); m["event"] == nil {
			result, _ := m["result"].(map[string]any)
			shown, ok := result["shown"].(bool)
			if !ok {
				t.Fatalf("%v", m)
			}
			return shown
		}
	}
}

func quoted(text string) string { return `"` + strings.ReplaceAll(text, `"`, `\"`) + `"` }
