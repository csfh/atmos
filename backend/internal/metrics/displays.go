package metrics

import (
	"fmt"
	"slices"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "displays.connected", On: Every(polled), Key: "name",
		Columns: []Column{
			TextColumn("name"), TextColumn("title"), TextColumn("called"), FlagColumn("on"), FlagColumn("focused"),
			// Its size and rate now, and all that it offers. For a menu there is each size once, and each rate for the
			// size that it has.
			TextColumn("mode"), ListColumn("modes"), OptionsColumn("resolutions"), OptionsColumn("rates"),
			NumberColumn("scale", Factor), OptionsColumn("scales"), TextColumn("rotation"), OptionsColumn("rotations"),
			// Its place and size among the others. One that is off or shows the same as another has no size.
			NumberColumn("x", Points), NumberColumn("y", Points), NumberColumn("width", Points), NumberColumn("height", Points),
		},
		Read: displays,
	})
}

// setDisplay offers the action that sets one thing of a display with one of Omarchy's commands. A bad mode or scale can
// leave nothing to click on, so what these do goes back by itself.
func setDisplay(name, takes, command string, now func(monitor) string, offered func(monitor) []string, words func(string) string, between func(was, now string, words Words) Words) {
	change := func(h *Host, a Args, to string) error {
		if err := h.Run(command, "--monitor", a.Text("display"), to); err != nil {
			return err
		}
		// The command doesn't say whether the display took it.
		took := func(h *Host) bool { m, err := connected(h, a.Text("display")); return err == nil && now(m) == to }
		if !h.Await(3*time.Second, took) {
			return fmt.Errorf("the display didn't accept the new %s", takes)
		}
		return nil
	}
	Offer(Action{
		Name: name, Takes: []Column{TextColumn("display"), TextColumn(takes)}, Table: "displays.connected", Between: between,
		Run: func(h *Host, a Args) (string, error) {
			m, err := connected(h, a.Text("display"))
			if err != nil {
				return "", err
			}
			if !h.Restoring() && !slices.Contains(offered(m), a.Text(takes)) {
				return "", fmt.Errorf("this display doesn't offer the %s %s", takes, words(a.Text(takes)))
			}
			return "", change(h, a, a.Text(takes))
		},
		Changes: func(h *Host, a Args) (Effect, error) {
			m, err := connected(h, a.Text("display"))
			return Effect{
				Of: displayName(h, a.Text("display")), Was: now(m), Now: a.Text(takes), Called: words,
				Undo: Back(name, a.With(takes, now(m))), Trial: true,
			}, err
		},
	})
}

// connected is a display, by the name of its output.
func connected(h *Host, display string) (monitor, error) {
	all, err := monitors(h)
	if err != nil {
		return monitor{}, err
	}
	i := slices.IndexFunc(all, func(m monitor) bool { return m.Name == display })
	if i < 0 {
		return monitor{}, fmt.Errorf("the display %s is not connected", display)
	}
	return all[i], nil
}

func displays(h *Host) ([]Row, error) {
	all, err := monitors(h)
	if err != nil {
		return nil, err
	}
	var rows []Row
	for _, m := range all {
		w, high := m.size()
		rows = append(rows, Row{
			"name": m.Name, "title": m.title(), "called": m.called(all), "on": !m.Disabled, "focused": m.Focused,
			"mode": m.mode().String(), "modes": m.modeNames(), "resolutions": m.resolutions(), "rates": m.rates(),
			"scale": round(m.Scale, 2), "scales": m.scaling(), "rotation": m.rotation(), "rotations": turns(),
			"x": m.X, "y": m.Y, "width": float64(w), "height": float64(high),
		})
	}
	sortRows(rows, "name")
	return rows, nil
}
