package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "diagnostics.hardware", On: Every(time.Minute), Key: "part",
		Columns: []Column{TextColumn("part"), TextColumn("result"), TextColumn("about")},
		Read:    rollcall,
	})
}

// The parts that are checked. Omarchy would also look for failed services, which are among the problems already.
var parts = []string{"wifi", "bluetooth", "audio-output", "audio-input", "panel", "backlight", "touchpad", "graphics", "battery"}

// rollcall is whether the parts of this machine work, as Omarchy finds without waking or changing any: each one is a
// "pass", a "fail" or a "skip". Those that the machine doesn't have are left out.
func rollcall(h *Host) ([]Row, error) {
	if !h.Has("omarchy-rollcall") {
		return nil, Absent("this version of Omarchy can't check the hardware")
	}
	// It ends as if it had failed when one of them has.
	out, failed := h.Command("omarchy-rollcall", append([]string{"--json"}, parts...)...)
	var said struct {
		Checks []struct{ ID, Result, Detail string }
	}
	if err := json.Unmarshal([]byte(out), &said); err != nil {
		return nil, errors.Join(failed, fmt.Errorf("omarchy-rollcall: %w", err))
	}
	var rows []Row
	for _, c := range said.Checks {
		about := c.Detail
		if c.Result != "fail" { // the drivers matter to who looks for a fault
			about, _, _ = strings.Cut(about, " (")
		}
		if c.Result == "skip" && isAbsent(about) {
			continue
		}
		rows = append(rows, Row{"part": c.ID, "result": c.Result, "about": about})
	}
	return rows, nil
}

func isAbsent(why string) bool {
	return why == "not a laptop" || why == "tablet or detachable" || strings.HasPrefix(why, "no ")
}
