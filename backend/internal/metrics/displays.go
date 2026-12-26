package metrics

import (
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

type monitor struct {
	Name, Description, Make, Model string
	Width, Height, X, Y            float64
	RefreshRate, Scale             float64
	Transform                      int
	Disabled, Focused, VRR         bool
	AvailableModes                 []string
	MirrorOf                       string
}

func monitors(h *Host) ([]monitor, error) {
	var all []monitor
	return all, h.Hyprland("monitors all", &all)
}

//go:embed identify.qml
var identifyQML string

// identify shows on every display what it is called.
func identify(h *Host, _ Args) (string, error) {
	all, err := monitors(h)
	if err != nil {
		return "", err
	}
	if !h.Has("qs") {
		// These are only on the display in use, which still is all there is to see with one.
		for _, m := range all {
			if err == nil && !m.Disabled {
				err = h.Run("hyprctl", "notify", "1", "4000", "0", "fontsize:40", m.Name+" "+m.title())
			}
		}
		return "", err
	}
	file := h.Home(".local/state/atmos/identify.qml")
	if err := h.Edit(file, func(string) (string, error) { return identifyQML, nil }); err != nil {
		return "", err
	}
	titles := map[string]string{}
	for _, m := range all {
		titles[m.Name] = m.title()
	}
	said, err := json.Marshal(titles)
	if err != nil {
		return "", err
	}
	variables := []string{"ATMOS_DISPLAYS=" + string(said)}
	// Without the theme's colors it has its own.
	colors, _ := themeColors(h)
	for _, c := range colors {
		if name := c["name"]; name == "background" || name == "foreground" {
			variables = append(variables, fmt.Sprintf("ATMOS_%s=%s", strings.ToUpper(name.(string)), c["value"]))
		}
	}
	// Pressed again while they are there, nothing more is shown.
	return "", h.LaunchWith(variables, "qs", "--no-duplicate", "--path", file)
}

func init() {
	Register(Table{
		Name: "displays.connected", On: Every(polled), Key: "name",
		Columns: []Column{
			TextColumn("name"), TextColumn("title"), FlagColumn("on"), TextColumn("mode"), TextColumn("modes"),
			NumberColumn("scale", Factor), TextColumn("scales"), TextColumn("rotation"), FlagColumn("focused"),
			// Its place and size among the others. One that is off or shows the same as another has no size.
			NumberColumn("x", Points), NumberColumn("y", Points), NumberColumn("width", Points), NumberColumn("height", Points),
		},
		Read: displays,
	})
	// A bad mode or scale can leave nothing to click on, so these go back by themselves.
	arrange := func(name, takes, command string, now func(monitor) string, offered func(monitor) []string, words func(string) string) {
		find := func(h *Host, a Args) (monitor, error) {
			all, err := monitors(h)
			if err != nil {
				return monitor{}, err
			}
			i := slices.IndexFunc(all, func(m monitor) bool { return m.Name == a.Text("display") })
			if i < 0 {
				return monitor{}, notConnected(a.Text("display"))
			}
			return all[i], nil
		}
		change := func(h *Host, a Args, to string) error {
			if err := h.Run(command, "--monitor", a.Text("display"), to); err != nil || h.Pretending() {
				return err
			}
			// The command doesn't say whether the display took it.
			for range 30 {
				if m, err := find(h.Fresh(), a); err == nil && now(m) == to {
					return nil
				}
				time.Sleep(100 * time.Millisecond)
			}
			return fmt.Errorf("the display didn't accept %s", words(to))
		}
		Offer(Action{
			Name: name, Takes: []Column{TextColumn("display"), TextColumn(takes)}, Each: "display", Of: "displays.connected",
			Run: func(h *Host, a Args) (string, error) {
				m, err := find(h, a)
				if err != nil {
					return "", err
				}
				if !slices.Contains(offered(m), a.Text(takes)) {
					return "", fmt.Errorf("this display doesn't offer %s", words(a.Text(takes)))
				}
				return "", change(h, a, a.Text(takes))
			},
			Undo: func(h *Host, a Args) (func(*Host) error, error) {
				m, err := find(h, a)
				return func(h *Host) error { return change(h, a, now(m)) }, err
			},
			Logs: func(h *Host, a Args) string {
				m, _ := find(h, a)
				return fmt.Sprintf("%s: %s → %s", displayName(h, a.Text("display")), words(now(m)), words(a.Text(takes)))
			},
			Back: func(h *Host, a Args) Args {
				m, err := find(h, a)
				if err != nil {
					return nil
				}
				return a.With(takes, now(m))
			},
		})
	}
	rotations := func(monitor) []string { return []string{"0", "90", "180", "270"} }
	arrange("displays.set_mode", "mode", "omarchy-hyprland-monitor-resolution", monitor.mode, monitor.modes, func(mode string) string {
		size, rate, _ := strings.Cut(mode, "@")
		return strings.Replace(size, "x", " × ", 1) + " at " + rate + " Hz"
	})
	arrange("displays.set_scale", "scale", "omarchy-hyprland-monitor-scaling", monitor.scale, monitor.scales, func(scale string) string { return scale + "×" })
	arrange("displays.set_rotation", "rotation", "omarchy-hyprland-monitor-rotate", monitor.rotation, rotations, func(turn string) string { return turn + "°" })
	Offer(Action{Name: "displays.identify", Run: identify})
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
			said := make([]Row, len(all))
			var asked sync.WaitGroup
			for i, m := range all {
				asked.Go(func() {
					if v, err := brightness(h, m.Name); err == nil {
						said[i] = Row{"name": m.Name, "brightness": float64(v)}
					}
				})
			}
			asked.Wait()
			return slices.DeleteFunc(said, func(r Row) bool { return r == nil }), nil
		},
	})
	Offer(Action{
		Name: "displays.set_brightness", Takes: []Column{TextColumn("display"), NumberColumn("brightness", Percent)}, Of: "displays.light",
		Run: func(h *Host, a Args) (string, error) {
			name, to := a.Text("display"), int(math.Round(a.Number("brightness")))
			if to < 1 || to > 100 {
				return "", errors.New("brightness must be from 1% to 100%")
			}
			all, err := monitors(h)
			if err != nil {
				return "", err
			}
			if !slices.ContainsFunc(all, func(m monitor) bool { return m.Name == name }) {
				return "", notConnected(name)
			}
			// The command does nothing, and doesn't say so, while another one of it runs.
			for range 3 {
				if err := setBrightness(h, name, to); err != nil || h.Pretending() {
					return "", err
				}
				if now, err := brightness(h.Fresh(), name); err == nil && now >= to-2 && now <= to+2 {
					return "", nil
				}
				time.Sleep(200 * time.Millisecond)
			}
			return "", fmt.Errorf("the display didn't accept %d%%", to)
		},
		Logs: func(h *Host, a Args) string {
			name, now := displayName(h, a.Text("display")), fmt.Sprintf("%.0f%%", a.Number("brightness"))
			if was, err := brightness(h, a.Text("display")); err == nil {
				return fmt.Sprintf("%s: %d%% → %s", name, was, now)
			}
			return name + ": " + now
		},
		Back: func(h *Host, a Args) Args {
			was, err := brightness(h, a.Text("display"))
			if err != nil {
				return nil
			}
			return a.With("brightness", float64(was))
		},
	})
	// One could end up where the pointer can't follow, so this goes back by itself as well.
	Offer(Action{
		Name: "displays.arrange", Takes: []Column{TextColumn("layout")}, Of: "displays.connected",
		Run: func(h *Host, a Args) (string, error) {
			return "", place(h, a.Text("layout"))
		},
		Logs: func(h *Host, a Args) string { return rearranged(h, a.Text("layout")) },
		Back: func(h *Host, a Args) Args {
			now, err := layout(h)
			if err != nil {
				return nil
			}
			return a.With("layout", strings.Join(spots(now), " "))
		},
		Undo: func(h *Host, _ Args) (func(*Host) error, error) {
			now, err := layout(h)
			return func(h *Host) error {
				there, err := layout(h.Fresh())
				if err != nil {
					return err
				}
				// One may have been unplugged since.
				back := slices.DeleteFunc(slices.Clone(now), func(s screen) bool {
					return !slices.ContainsFunc(there, func(t screen) bool { return t.name == s.name })
				})
				if len(back) == 0 {
					return nil
				}
				return h.Run("omarchy-hyprland-monitor-layout", spots(back)...)
			}, err
		},
	})
}

// rearranged says where each display is and will be, written as it is asked for, in the order of
// their names.
func rearranged(h *Host, to string) string {
	now, err := layout(h)
	if err != nil {
		return ""
	}
	was, next := spots(now), strings.Fields(to)
	slices.Sort(was)
	slices.Sort(next)
	return "Displays: " + strings.Join(was, " ") + " → " + strings.Join(next, " ")
}

// screen is where a display is among the others, in points: pixels after its scale.
type screen struct {
	name       string
	x, y, w, h int
}

// layout is every display that has a place of its own.
func layout(h *Host) ([]screen, error) {
	all, err := monitors(h)
	if err != nil {
		return nil, err
	}
	var out []screen
	for _, m := range all {
		if w, high := m.size(); w > 0 {
			out = append(out, screen{m.Name, int(m.X), int(m.Y), w, high})
		}
	}
	return out, nil
}

// size is how much room it takes among the others.
func (m monitor) size() (w, h int) {
	if m.Disabled || m.Scale <= 0 || m.MirrorOf != "" && m.MirrorOf != "none" {
		return 0, 0
	}
	w, h = int(math.Round(m.Width/m.Scale)), int(math.Round(m.Height/m.Scale))
	if m.Transform%2 == 1 {
		return h, w
	}
	return w, h
}

func spots(all []screen) []string {
	out := make([]string, len(all))
	for i, s := range all {
		out[i] = fmt.Sprintf("%s=%dx%d", s.name, s.x, s.y)
	}
	return out
}

// notConnected is why nothing can be done with a display, by the name of its output.
func notConnected(display string) error {
	return fmt.Errorf("the display %s is not connected", display)
}

// place puts every display where `to` says, as in `eDP-1=0x0 DP-1=1440x0`.
func place(h *Host, to string) error {
	now, err := layout(h)
	if err != nil {
		return err
	}
	if len(now) < 2 {
		return errors.New("there is only one display")
	}
	parts := strings.Fields(to)
	if len(parts) != len(now) {
		return errors.New("the connected displays have changed")
	}
	next := make([]screen, 0, len(now))
	for _, part := range parts {
		name, spot, _ := strings.Cut(part, "=")
		i := slices.IndexFunc(now, func(s screen) bool { return s.name == name })
		if i < 0 || slices.ContainsFunc(next, func(s screen) bool { return s.name == name }) {
			return errors.New("the connected displays have changed")
		}
		x, y, _ := strings.Cut(spot, "x")
		s := now[i]
		var err1, err2 error
		s.x, err1 = strconv.Atoi(x)
		s.y, err2 = strconv.Atoi(y)
		if err := errors.Join(err1, err2); err != nil || max(s.x, -s.x, s.y, -s.y) > 100_000 {
			return fmt.Errorf("%q is no place", part)
		}
		next = append(next, s)
	}
	if err := fits(next); err != nil {
		return err
	}
	if err := h.Run("omarchy-hyprland-monitor-layout", spots(next)...); err != nil || h.Pretending() {
		return err
	}
	// The command doesn't say whether Hyprland took it.
	for range 30 {
		there, err := layout(h.Fresh())
		if err == nil && !slices.ContainsFunc(next, func(s screen) bool { return !slices.Contains(there, s) }) {
			return nil
		}
		time.Sleep(100 * time.Millisecond)
	}
	return errors.New("the displays did not move")
}

// fits says why displays can't be like this. The pointer goes from one to the next where they touch.
func fits(all []screen) error {
	between := func(a, a2, b, b2 int) int { return min(a2, b2) - max(a, b) }
	reached := all[:1:1]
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

func round(v float64, places int) float64 {
	p := math.Pow10(places)
	return math.Round(v*p) / p
}

// mode is written as Omarchy's command takes it.
func (m monitor) mode() string {
	return fmt.Sprintf("%.0fx%.0f@%s", m.Width, m.Height, luaValue(round(m.RefreshRate, 2)))
}

func (m monitor) rotation() string {
	return [...]string{"0", "90", "180", "270"}[m.Transform&3]
}

// legal are the words at the end of a maker's name that nobody says.
var legal = []string{"inc", "corp", "corporation", "co", "ltd", "llc", "gmbh", "company", "computer", "electronics", "electric"}

// title is what people call a display: `ASUSTek PA32QCV`. The panel of a laptop has only a code.
func (m monitor) title() string {
	for _, inside := range []string{"eDP", "LVDS", "DSI"} {
		if strings.HasPrefix(m.Name, inside) {
			return "Built-in display"
		}
	}
	maker := strings.Fields(m.Make)
	for len(maker) > 1 && slices.Contains(legal, strings.ToLower(strings.Trim(maker[len(maker)-1], ".,"))) {
		maker = maker[:len(maker)-1]
	}
	if title := strings.TrimSpace(strings.TrimRight(strings.Join(maker, " "), ",") + " " + m.Model); title != "" {
		return title
	}
	return m.Description
}

// displayName is what to call the display that is plugged in there. Two of one model are told apart
// by where, as the app does.
func displayName(h *Host, name string) string {
	all, _ := monitors(h)
	i := slices.IndexFunc(all, func(m monitor) bool { return m.Name == name })
	if i < 0 || all[i].title() == "" {
		return name
	}
	title := all[i].title()
	if slices.ContainsFunc(all, func(m monitor) bool { return m.Name != name && m.title() == title }) {
		return title + " (" + name + ")"
	}
	return title
}

// modes lists what the screen offers once each, the largest first.
func (m monitor) modes() []string {
	now := m.mode()
	out := []string{}
	for _, text := range m.AvailableModes {
		size, rate, _ := strings.Cut(strings.TrimSuffix(text, "Hz"), "@")
		var hertz float64
		fmt.Sscan(rate, &hertz)
		mode := size + "@" + luaValue(round(hertz, 2))
		if !slices.Contains(out, mode) {
			out = append(out, mode)
		}
	}
	if !slices.Contains(out, now) {
		out = append(out, now)
	}
	slices.SortStableFunc(out, func(a, b string) int {
		var aw, ah, ar, bw, bh, br float64
		fmt.Sscanf(a, "%fx%f@%f", &aw, &ah, &ar)
		fmt.Sscanf(b, "%fx%f@%f", &bw, &bh, &br)
		if d := bw*bh - aw*ah; d != 0 {
			return int(math.Copysign(1, d))
		}
		return int(math.Copysign(1, br-ar))
	})
	return out
}

func (m monitor) scale() string { return luaValue(round(m.Scale, 2)) }

// scales lists the usual scales, each moved to the next one that gives the screen whole pixels,
// which is what Omarchy's command does with it too.
func (m monitor) scales() []string {
	now := m.scale()
	found := []float64{round(m.Scale, 2)}
	sides := gcd(int(m.Width)*120, int(m.Height)*120)
	for _, s := range []float64{1, 1.25, 1.5, 1.6, 2, 2.5, 3, 4} {
		k := int(math.Round(s * 120))
		for k < sides && sides%k != 0 {
			k++
		}
		if v := round(float64(k)/120, 2); k <= sides && v <= 4 && m.Width/v >= 640 && !slices.Contains(found, v) {
			found = append(found, v)
		}
	}
	slices.Sort(found)
	out := make([]string, len(found))
	for i, v := range found {
		out[i] = luaValue(v)
	}
	if !slices.Contains(out, now) {
		out = append(out, now)
	}
	return out
}

func gcd(a, b int) int {
	for b != 0 {
		a, b = b, a%b
	}
	return a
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
			"name": m.Name, "title": m.title(), "on": !m.Disabled, "mode": m.mode(), "modes": strings.Join(m.modes(), " "),
			"scale": round(m.Scale, 2), "scales": strings.Join(m.scales(), " "), "rotation": m.rotation(), "focused": m.Focused,
			"x": m.X, "y": m.Y, "width": float64(w), "height": float64(high),
		})
	}
	sortRows(rows, "name")
	return rows, nil
}
