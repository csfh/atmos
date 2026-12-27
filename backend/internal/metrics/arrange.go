package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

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
			was := strings.Join(spots(screens(all)), " ")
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

// screen is where a display is among the others, in points: pixels after its scale.
type screen struct {
	name       string
	x, y, w, h int
}

// layout is every display that has a place of its own.
func layout(h *Host) ([]screen, error) {
	all, err := monitors(h)
	return screens(all), err
}

func screens(all []monitor) []screen {
	var out []screen
	for _, m := range all {
		if w, high := m.size(); w > 0 {
			out = append(out, screen{m.Name, int(m.X), int(m.Y), w, high})
		}
	}
	return out
}

// arranged is a layout in words: "Dell left of Built-in display". If any of its displays isn't there now, nobody
// knows how large that was, and all of the layout is as it was written.
func arranged(all []monitor, layout string) string {
	placed, err := standing(screens(all), strings.Fields(layout))
	if err != nil {
		return layout
	}
	// Along one side, if none reaches past where the next begins.
	along := func(word string, side func(screen) (at, long int)) string {
		slices.SortFunc(placed, func(a, b screen) int {
			one, _ := side(a)
			other, _ := side(b)
			return cmp.Or(cmp.Compare(one, other), cmp.Compare(a.name, b.name))
		})
		names := make([]string, len(placed))
		for i, s := range placed {
			names[i] = s.name
			if j := slices.IndexFunc(all, func(m monitor) bool { return m.Name == s.name }); j >= 0 {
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
		along(" left of ", func(s screen) (int, int) { return s.x, s.w }),
		along(" above ", func(s screen) (int, int) { return s.y, s.h }),
		along(", ", func(screen) (int, int) { return 0, 0 }),
	)
}

func spots(all []screen) []string {
	out := make([]string, len(all))
	for i, s := range all {
		out[i] = fmt.Sprintf("%s=%dx%d", s.name, s.x, s.y)
	}
	return out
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
			return !slices.ContainsFunc(now, func(s screen) bool { return s.name == name })
		})
	case len(now) < 2:
		return errors.New("there is only one display")
	case len(parts) != len(now):
		return errMoved
	}
	next, err := standing(now, parts)
	if err != nil {
		return err
	}
	if err := fits(next); err != nil && !h.Restoring() {
		return err
	}
	if err := h.Run("omarchy-hyprland-monitor-layout", spots(next)...); err != nil {
		return err
	}
	// The command doesn't say whether Hyprland took it.
	moved := func(h *Host) bool {
		there, err := layout(h)
		return err == nil && !slices.ContainsFunc(next, func(s screen) bool { return !slices.Contains(there, s) })
	}
	if !h.Await(3*time.Second, moved) {
		return errors.New("the displays did not move")
	}
	return nil
}

var errMoved = errors.New("the connected displays have changed")

// standing is where the displays are once each is at the spot that these say.
func standing(now []screen, spots []string) ([]screen, error) {
	next := make([]screen, 0, len(now))
	for _, spot := range spots {
		name, at, _ := strings.Cut(spot, "=")
		named := func(s screen) bool { return s.name == name }
		i := slices.IndexFunc(now, named)
		if i < 0 || slices.ContainsFunc(next, named) {
			return nil, errMoved
		}
		x, y, _ := strings.Cut(at, "x")
		s := now[i]
		var err1, err2 error
		s.x, err1 = strconv.Atoi(x)
		s.y, err2 = strconv.Atoi(y)
		if err := errors.Join(err1, err2); err != nil || max(s.x, -s.x, s.y, -s.y) > 100_000 {
			return nil, fmt.Errorf("%q is no place", spot)
		}
		next = append(next, s)
	}
	return next, nil
}

// fits says why displays can't be like this. The pointer goes from one to the next where they touch.
func fits(all []screen) error {
	between := func(a, a2, b, b2 int) int { return min(a2, b2) - max(a, b) }
	reached := slices.Clip(all[:min(1, len(all))])
	for i := 0; i < len(reached); i++ {
		for _, s := range all {
			r := reached[i]
			across, down := between(r.x, r.x+r.w, s.x, s.x+s.w), between(r.y, r.y+r.h, s.y, s.y+s.h)
			if r.name != s.name && across > 0 && down > 0 {
				return fmt.Errorf("%s and %s would overlap", r.name, s.name)
			}
			touch := across == 0 && down > 0 || down == 0 && across > 0
			if touch && !slices.Contains(reached, s) {
				reached = append(reached, s)
			}
		}
	}
	if len(reached) < len(all) {
		return errors.New("each display must touch another one")
	}
	return nil
}
