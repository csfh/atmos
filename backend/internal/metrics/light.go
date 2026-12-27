package metrics

import (
	"errors"
	"fmt"
	"math"
	"slices"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// One display alone has displays.brightness, and asking a screen over its cable takes a moment.
	Register(Table{
		Name: "displays.light", On: Every(15 * time.Second), Key: "name",
		Columns: []Column{TextColumn("name"), NumberColumn("brightness", Percent)},
		Read: func(h *Host) ([]Row, error) {
			all, err := monitors(h)
			if err != nil {
				return nil, err
			}
			all = slices.DeleteFunc(all, func(m monitor) bool { return m.Disabled })
			if len(all) < 2 {
				return nil, nil
			}
			// All at once, as each may take as long as a reading may.
			said, problems := make([]Row, len(all)), make([]error, len(all))
			var asked sync.WaitGroup
			for i, m := range all {
				asked.Go(func() {
					v, err := brightness(h, m.Name)
					if err != nil {
						problems[i] = err
						return
					}
					said[i] = Row{"name": m.Name, "brightness": float64(v)}
				})
			}
			asked.Wait()
			// Not every screen lets a computer change it. That none does may have another reason.
			said = slices.DeleteFunc(said, func(r Row) bool { return r == nil })
			if len(said) == 0 {
				return nil, problems[0]
			}
			return said, nil
		},
	})
	Offer(Action{
		Name: "displays.set_brightness", Takes: []Column{TextColumn("display"), NumberColumn("brightness", Percent)}, Table: "displays.light",
		Run: func(h *Host, a Args) (string, error) {
			name, to := a.Text("display"), int(math.Round(a.Number("brightness")))
			if to < 1 || to > 100 {
				return "", errors.New("brightness must be from 1% to 100%")
			}
			if _, err := connected(h, name); err != nil {
				return "", err
			}
			near := func(h *Host) bool { now, err := brightness(h, name); return err == nil && now >= to-2 && now <= to+2 }
			// The command does nothing, and doesn't say so, while another one of it runs.
			for range 3 {
				if err := setBrightness(h, name, to); err != nil {
					return "", err
				}
				if h.Await(200*time.Millisecond, near) {
					return "", nil
				}
			}
			return "", fmt.Errorf("the display didn't accept %d%%", to)
		},
		Changes: func(h *Host, a Args) (Effect, error) {
			does := Effect{Of: displayName(h, a.Text("display")), Now: fmt.Sprintf("%.0f%%", a.Number("brightness"))}
			if was, err := brightness(h, a.Text("display")); err == nil {
				does.Was, does.Undo = fmt.Sprintf("%d%%", was), Back("displays.set_brightness", a.With("brightness", float64(was)))
			}
			return does, nil
		},
	})
}
