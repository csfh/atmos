package metrics

import (
	"context"
	"encoding/json"
	"fmt"
	"slices"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Attend(Duty{Name: "camera.remembered", Follows: []string{"camera.connected"}, Run: keepCameras})
}

// lensFile has what was set of each webcam. Most forget it once they are unplugged, so they are told again.
const lensFile = ".local/state/atmos/cameras.json"

func rememberLens(h *Host, c camera, name, raw string) error {
	return h.Edit(h.Home(lensFile), func(text string) (string, error) {
		all := map[string]map[string]string{}
		_ = json.Unmarshal([]byte(text), &all) // what can't be read is of no use
		if all[c.id] == nil {
			all[c.id] = map[string]string{}
		}
		all[c.id][name] = raw
		out, err := json.MarshalIndent(all, "", "  ")
		return string(out) + "\n", err
	})
}

// keepCameras tells each webcam what was set of it, whenever it is plugged in.
func keepCameras(ctx context.Context, h *Host) error {
	told := map[string]string{}
	for {
		h := h.Fresh()
		all := cameras(h)
		for _, c := range all {
			if told[c.id] == c.plugged {
				continue
			}
			told[c.id] = c.plugged
			if err := tellCamera(h, c); err != nil {
				return fmt.Errorf("%s: %w", c.title, err)
			}
		}
		for id := range told {
			if !slices.ContainsFunc(all, func(c camera) bool { return c.id == id }) {
				delete(told, id)
			}
		}
		select {
		case <-ctx.Done():
			return nil
		case <-time.After(5 * time.Second):
		}
	}
}

func tellCamera(h *Host, c camera) error {
	text, err := h.Text(h.Home(lensFile))
	if err != nil || text == "" {
		return err
	}
	var all map[string]map[string]string
	if err := json.Unmarshal([]byte(text), &all); err != nil {
		return nil // it is written anew with the next change
	}
	// What does something by itself comes before what it does, which could not be set else. What the webcam refuses isn't
	// tried again: that would also take back what was set with another program since.
	for _, l := range lenses {
		if raw, ok := all[c.id][l.name]; ok && l.by == "" {
			_ = setLens(h, c, l.name, raw)
		}
	}
	for _, l := range lenses {
		if raw, ok := all[c.id][l.name]; ok && l.by != "" {
			_ = setLens(h, c, l.name, raw) // refused while that is on
		}
	}
	return nil
}
