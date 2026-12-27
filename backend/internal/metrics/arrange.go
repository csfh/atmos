package metrics

import (
	"cmp"
	"errors"
	"slices"
	"strings"
	"time"

	"github.com/csfh/atmos/backend/internal/arrange"
	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// One could end up where the pointer can't follow, so this goes back by itself as well.
	Offer(Action{
		Name: "displays.arrange", Takes: []Column{TextColumn("layout")}, Table: "displays.connected", Between: onlyPlaces,
		Run: func(h *Host, a Args) (string, error) {
			return "", place(h, a.Text("layout"))
		},
		Changes: func(h *Host, a Args) (Effect, error) {
			all, err := monitors(h)
			was := strings.Join(arrange.Spots(screens(all)), " ")
			return Effect{
				Was: byName(was), Now: byName(a.Text("layout")), Called: func(to string) string { return arranged(all, to) }, Undo: Back("displays.arrange", Args{"layout": was}), Trial: true,
			}, err
		},
	})
}

// onlyPlaces is what to say of a layout in which the displays stand as before, and only their places are others.
func onlyPlaces(_, _ string, words Words) Words {
	if words.Now != "" && words.Was == words.Now {
		words.What = "Positions"
	}
	return words
}

// byName is a layout in the order of the names of its displays.
func byName(layout string) string { return strings.Join(slices.Sorted(strings.FieldsSeq(layout)), " ") }

// layout is every display that has a place of its own.
func layout(h *Host) ([]arrange.Screen, error) {
	all, err := monitors(h)
	return screens(all), err
}

func screens(all []monitor) []arrange.Screen {
	var out []arrange.Screen
	for _, m := range all {
		if w, high := m.size(); w > 0 {
			out = append(out, arrange.Screen{Name: m.Name, X: int(m.X), Y: int(m.Y), W: w, H: high})
		}
	}
	return out
}

// arranged is a layout in words: "Dell left of Built-in display". If any of its displays isn't there now, nobody
// knows how large that was, and all of the layout is as it was written.
func arranged(all []monitor, layout string) string {
	placed, err := arrange.Standing(screens(all), strings.Fields(layout))
	if err != nil {
		return layout
	}
	// Along one side, if none reaches past where the next begins.
	along := func(word string, side func(arrange.Screen) (at, long int)) string {
		slices.SortFunc(placed, func(a, b arrange.Screen) int {
			one, _ := side(a)
			other, _ := side(b)
			return cmp.Or(cmp.Compare(one, other), cmp.Compare(a.Name, b.Name))
		})
		names := make([]string, len(placed))
		for i, s := range placed {
			names[i] = s.Name
			if j := slices.IndexFunc(all, func(m monitor) bool { return m.Name == s.Name }); j >= 0 {
				names[i] = all[j].called(all)
			}
			if at, long := side(s); i+1 < len(placed) {
				if next, _ := side(placed[i+1]); at+long > next {
					return ""
				}
			}
		}
		return strings.Join(names, word)
	}
	return cmp.Or(
		along(" left of ", func(s arrange.Screen) (int, int) { return s.X, s.W }),
		along(" above ", func(s arrange.Screen) (int, int) { return s.Y, s.H }),
		along(", ", func(arrange.Screen) (int, int) { return 0, 0 }),
	)
}

// place puts every display where `to` says, as in `eDP-1=0x0 DP-1=1440x0`.
func place(h *Host, to string) error {
	now, err := layout(h)
	if err != nil {
		return err
	}
	parts := strings.Fields(to)
	switch {
	case h.Restoring(): // one may have been unplugged since
		parts = slices.DeleteFunc(parts, func(part string) bool {
			name, _, _ := strings.Cut(part, "=")
			return !slices.ContainsFunc(now, func(s arrange.Screen) bool { return s.Name == name })
		})
	case len(now) < 2:
		return errors.New("there is only one display")
	case len(parts) != len(now):
		return arrange.ErrMoved
	}
	next, err := arrange.Standing(now, parts)
	if err != nil {
		return err
	}
	if err := arrange.Fits(next); err != nil && !h.Restoring() {
		return err
	}
	if err := h.Run("omarchy-hyprland-monitor-layout", arrange.Spots(next)...); err != nil {
		return err
	}
	// The command doesn't say whether Hyprland took it.
	moved := func(h *Host) bool {
		there, err := layout(h)
		return err == nil && !slices.ContainsFunc(next, func(s arrange.Screen) bool { return !slices.Contains(there, s) })
	}
	if !h.Await(3*time.Second, moved) {
		return errors.New("the displays did not move")
	}
	return nil
}
