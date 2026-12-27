package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	_ "embed"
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

// allMonitors is what Hyprland is asked for those that are turned off as well.
const allMonitors = "monitors all"

func monitors(h *Host) (all []monitor, err error) { return all, h.Hyprland(allMonitors, &all) }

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
		if name := c.Text("name"); name == "background" || name == "foreground" {
			variables = append(variables, fmt.Sprintf("ATMOS_%s=%s", strings.ToUpper(name), c["value"]))
		}
	}
	// Pressed again while they are there, nothing more is shown.
	return "", h.LaunchWith(variables, "qs", "--no-duplicate", "--path", file)
}

func init() {
	Register(Table{
		Name: "displays.connected", On: Every(polled), Key: "name",
		Columns: []Column{
			TextColumn("name"), TextColumn("title"), TextColumn("called"), FlagColumn("on"), TextColumn("mode"), TextColumn("modes"),
			NumberColumn("scale", Factor), TextColumn("scales"), TextColumn("rotation"), FlagColumn("focused"),
			// Its place and size among the others. One that is off or shows the same as another has no size.
			NumberColumn("x", Points), NumberColumn("y", Points), NumberColumn("width", Points), NumberColumn("height", Points),
		},
		Read: displays,
	})
	rotations := func(monitor) []string { return []string{"0", "90", "180", "270"} }
	setDisplay("displays.set_mode", "mode", "omarchy-hyprland-monitor-resolution", func(m monitor) string { return m.mode().String() }, monitor.modes, func(mode string) string {
		size, rate, _ := strings.Cut(mode, "@")
		return strings.Replace(size, "x", " × ", 1) + " at " + rate + " Hz"
	})
	setDisplay("displays.set_scale", "scale", "omarchy-hyprland-monitor-scaling", monitor.scale, monitor.scaleNames, func(scale string) string { return scale + "×" })
	setDisplay("displays.set_rotation", "rotation", "omarchy-hyprland-monitor-rotate", monitor.rotation, rotations, func(turn string) string {
		if turn == "0" {
			return "None"
		}
		return turn + "°"
	})
	Offer(Action{Name: "displays.identify", Run: identify})
}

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
	// One could end up where the pointer can't follow, so this goes back by itself as well.
	Offer(Action{
		Name: "displays.arrange", Takes: []Column{TextColumn("layout")}, Table: "displays.connected",
		Run: func(h *Host, a Args) (string, error) {
			return "", place(h, a.Text("layout"))
		},
		Changes: func(h *Host, a Args) (Effect, error) {
			now, err := layout(h)
			was := strings.Join(spots(now), " ")
			return Effect{
				Was: byName(was), Now: byName(a.Text("layout")), Undo: Back("displays.arrange", Args{"layout": was}), Trial: true,
			}, err
		},
	})
}

// setDisplay offers the action that sets one thing of a display with one of Omarchy's commands. A bad mode or scale can
// leave nothing to click on, so what these do goes back by itself.
func setDisplay(name, takes, command string, now func(monitor) string, offered func(monitor) []string, words func(string) string) {
	change := func(h *Host, a Args, to string) error {
		if err := h.Run(command, "--monitor", a.Text("display"), to); err != nil {
			return err
		}
		// The command doesn't say whether the display took it.
		took := func(h *Host) bool { m, err := connected(h, a.Text("display")); return err == nil && now(m) == to }
		if !h.Await(3*time.Second, took) {
			return fmt.Errorf("the display didn't accept the %s %s", takes, words(to))
		}
		return nil
	}
	Offer(Action{
		Name: name, Takes: []Column{TextColumn("display"), TextColumn(takes)}, Table: "displays.connected",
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

func round(v float64, places int) float64 {
	p := math.Pow10(places)
	return math.Round(v*p) / p
}

// decimal is a number as people and programs write it, with no more digits than it has.
func decimal(v float64) string { return strconv.FormatFloat(v, 'f', -1, 64) }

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

// called is what to call a display among all. Two of one model are told apart by where they are plugged in.
func (m monitor) called(all []monitor) string {
	title := m.title()
	switch {
	case title == "":
		return m.Name
	case slices.ContainsFunc(all, func(other monitor) bool { return other.Name != m.Name && other.title() == title }):
		return title + " (" + m.Name + ")"
	}
	return title
}

// displayName is what the one is called that is plugged in there.
func displayName(h *Host, name string) string {
	all, _ := monitors(h)
	if i := slices.IndexFunc(all, func(m monitor) bool { return m.Name == name }); i >= 0 {
		return all[i].called(all)
	}
	return name
}

// mode is a size in pixels and a rate in hertz.
type mode struct{ width, height, rate float64 }

func (m mode) String() string {
	return fmt.Sprintf("%.0fx%.0f@%s", m.width, m.height, decimal(m.rate))
}

// mode is what it shows now. As text it is written as Omarchy's command takes it.
func (m monitor) mode() mode { return mode{m.Width, m.Height, round(m.RefreshRate, 2)} }

// modes lists what the screen offers once each, the largest first.
func (m monitor) modes() []string {
	all := []mode{m.mode()}
	for _, text := range m.AvailableModes { // such as 2256x1504@59.99Hz
		var one mode
		if _, err := fmt.Sscanf(text, "%fx%f@%f", &one.width, &one.height, &one.rate); err == nil {
			one.rate = round(one.rate, 2)
			all = append(all, one)
		}
	}
	slices.SortFunc(all, func(a, b mode) int {
		return cmp.Or(cmp.Compare(b.width*b.height, a.width*a.height), cmp.Compare(b.width, a.width), cmp.Compare(b.rate, a.rate))
	})
	var out []string
	for _, one := range slices.Compact(all) {
		out = append(out, one.String())
	}
	return out
}

func (m monitor) scale() string { return decimal(round(m.Scale, 2)) }

// scaleSteps is how many steps there are between two whole scales. Hyprland has no others.
const scaleSteps = 120

func scaleOf(steps int) string { return decimal(round(float64(steps)/scaleSteps, 2)) }

// scales lists the usual scales in those steps, each moved to the next one that gives the screen whole pixels,
// which is what Omarchy's command does with it too. The one in use is always there.
func (m monitor) scales() []int {
	now := int(math.Round(m.Scale * scaleSteps))
	found := []int{now}
	sides := gcd(int(m.Width)*scaleSteps, int(m.Height)*scaleSteps)
	for _, s := range []float64{1, 1.25, 1.5, 1.6, 2, 2.5, 3, 4} {
		k := int(math.Round(s * scaleSteps))
		for k < sides && sides%k != 0 {
			k++
		}
		same := func(had int) bool { return scaleOf(had) == scaleOf(k) }
		if k <= sides && k <= 4*scaleSteps && m.Width*scaleSteps/float64(k) >= 640 && !slices.ContainsFunc(found, same) {
			found = append(found, k)
		}
	}
	slices.Sort(found)
	return found
}

// scaleNames are the scales by the names that they are chosen by.
func (m monitor) scaleNames() []string {
	var names []string
	for _, k := range m.scales() {
		names = append(names, scaleOf(k))
	}
	return names
}

// fitting has for each scale how much then fits on the display, in whole points as it stands: "1.25=1536x864". One
// that was set elsewhere may leave a part of a point, and is by itself.
func (m monitor) fitting() []string {
	w, h := int(m.Width)*scaleSteps, int(m.Height)*scaleSteps
	if m.Transform%2 == 1 {
		w, h = h, w
	}
	var all []string
	for _, k := range m.scales() {
		name := scaleOf(k)
		if k > 0 && w%k == 0 && h%k == 0 {
			name = fmt.Sprintf("%s=%dx%d", name, w/k, h/k)
		}
		all = append(all, name)
	}
	return all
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
			"name": m.Name, "title": m.title(), "called": m.called(all), "on": !m.Disabled, "mode": m.mode().String(), "modes": strings.Join(m.modes(), " "),
			"scale": round(m.Scale, 2), "scales": strings.Join(m.fitting(), " "), "rotation": m.rotation(), "focused": m.Focused,
			"x": m.X, "y": m.Y, "width": float64(w), "height": float64(high),
		})
	}
	sortRows(rows, "name")
	return rows, nil
}
