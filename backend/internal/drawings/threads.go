package drawings

import (
	"cmp"
	"fmt"
	"slices"
	"strconv"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// Busy is how busy each thread of the processor is.
type Busy struct {
	Caption Said `json:"caption"`
	// Old is one whose numbers are from before.
	Old     bool     `json:"old,omitempty"`
	Threads []Thread `json:"threads"`
}

// Thread is one of them.
type Thread struct {
	Number int    `json:"number"`
	Name   string `json:"name"`
	// Usage is in percent, and Says the same in words.
	Usage float64 `json:"usage"`
	Says  string  `json:"says"`
}

// Threads are those of the processor.
func Threads(m machine.Machine) any {
	now := m.Reading("cpu.thread.usage")
	if now.State == metric.Pending {
		return Busy{Caption: Said{Reading: true}}
	}
	of, _ := metric.Named("cpu.usage")
	out := Busy{Old: now.State != metric.OK}
	for key, value := range now.Values {
		number, err := strconv.Atoi(key)
		usage, ok := value.(float64)
		if err != nil || !ok {
			continue
		}
		out.Threads = append(out.Threads, Thread{
			Number: number, Name: fmt.Sprint("Thread ", number), Usage: usage, Says: words.Value(of, usage, m.Home),
		})
	}
	slices.SortFunc(out.Threads, func(a, b Thread) int { return cmp.Compare(a.Number, b.Number) })
	says := fmt.Sprintf("%s in use across %d threads", shown(m, "cpu.usage"), len(out.Threads))
	if at := known(m, "cpu.frequency"); at != "" {
		says += " at " + at
	}
	out.Caption.Says = cmp.Or(words.Remark(now), says)
	return out
}
