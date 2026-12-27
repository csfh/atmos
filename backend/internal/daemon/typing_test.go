package daemon

import (
	"slices"
	"sync/atomic"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

// What is typed in a terminal is a request like any other, and is answered with what to print.
func TestWhatIsTypedIsAnsweredInLines(t *testing.T) {
	var on atomic.Bool
	socket, _, _ := start(t, &Daemon{Metrics: []metric.Metric{setting(&on, nil)}}, 0)
	c := dial(t, socket)
	keep := "This is undone in a few seconds. To keep it: atmos keep 1"
	for _, step := range []struct {
		typed string
		lines []any
	}{
		{`["get","a.switch"]`, []any{"a.switch\tOff"}},
		{`["set","a.switch","on"]`, []any{"a.switch: false → true", keep}},
		{`["set","a.switch","on"]`, []any{"a.switch was that already."}},
		{`["keep"]`, []any{"a.switch: false → true"}},
		{`["get","a.switch"]`, []any{"a.switch\tOn"}},
	} {
		got := c.reply(t, `{"op":"typed","names":`+step.typed+`}`)
		result, _ := got["result"].(map[string]any)
		if lines, _ := result["lines"].([]any); !slices.Equal(lines, step.lines) {
			t.Errorf("%s printed %v", step.typed, got)
		}
	}
	for _, wrong := range []string{`[]`, `["paint"]`, `["set","a.switch"]`, `["set","a.switch","loud"]`, `["run"]`, `["history"]`, `["history","a.b","soon"]`} {
		if got := c.reply(t, `{"op":"typed","names":`+wrong+`}`); got["ok"] != false {
			t.Errorf("%s: %v", wrong, got)
		}
	}
}
