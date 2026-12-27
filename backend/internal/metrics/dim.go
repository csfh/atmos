package metrics

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// dimmedFile says how bright the screens were, for when atmosd ends before it could tell them.
const dimmedFile = ".local/state/atmos/dimmed.json"

type dimming struct{ Was, To int }

func (d *desk) darken() {
	h := d.h.Fresh()
	screens, err := monitors(h)
	if err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: dim:", err)
		return
	}
	if d.were == nil {
		d.were = map[string]dimming{} // else one is still dark from last time
	}
	for _, s := range screens {
		if now, err := brightness(h, s.Name); err == nil && !s.Disabled && now > dimTo {
			d.were[s.Name] = dimming{Was: now, To: dimTo}
		}
	}
	// Before any goes dark, so that none can stay that way.
	if err := d.remember(); err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: dim:", err)
		d.were = nil
		return
	}
	for name, s := range d.were {
		if err := setBrightness(h, name, s.To); err != nil {
			fmt.Fprintf(os.Stderr, "atmosd: dim %s: %v\n", name, err)
		}
	}
}

// brighten also works while the duty ends. A screen that is just turning on may not listen yet.
func (d *desk) brighten() {
	h := d.h.Lasting()
	for try := range 5 {
		for name, s := range d.were {
			if setBrightness(h, name, s.Was) != nil {
				continue
			}
			if now, err := brightness(h.Fresh(), name); err == nil && now != s.To {
				delete(d.were, name)
			}
		}
		if len(d.were) == 0 {
			break
		}
		if try < 4 {
			time.Sleep(time.Second)
		}
	}
	if err := d.remember(); err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: dim:", err)
	}
}

// recover puts back what an atmosd that was cut off left dark, unless somebody changed it since.
func (d *desk) recover() {
	text, err := d.h.Text(d.h.Home(dimmedFile))
	if err != nil || text == "" || json.Unmarshal([]byte(text), &d.were) != nil {
		return
	}
	for name, s := range d.were {
		if now, err := brightness(d.h, name); err == nil && now != s.To {
			delete(d.were, name)
		}
	}
	d.brighten()
}

func (d *desk) remember() error {
	return d.h.Edit(d.h.Home(dimmedFile), func(string) (string, error) {
		if len(d.were) == 0 {
			return "", nil
		}
		out, err := json.Marshal(d.were)
		return string(out) + "\n", err
	})
}

func brightness(h *Host, screen string) (int, error) {
	said, err := h.Command("omarchy-brightness-display", "--monitor", screen)
	if err != nil {
		return 0, err
	}
	v, err := strconv.ParseFloat(strings.TrimSuffix(strings.TrimSpace(said), "%"), 64)
	return int(math.Round(v)), err
}

func setBrightness(h *Host, screen string, percent int) error {
	return h.Run("omarchy-brightness-display", "--no-osd", "--monitor", screen, fmt.Sprintf("%d%%", percent))
}
