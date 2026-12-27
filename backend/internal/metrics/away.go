package metrics

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
	"time"

	"github.com/csfh/atmos/backend/internal/idle"
	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	// ownSettings holds what Omarchy has no setting for and atmosd does itself.
	ownSettings = ".config/atmos/atmosd.json"
	// dimmedFile says how bright the screens were, for when atmosd ends before it could tell them.
	dimmedFile = ".local/state/atmos/dimmed.json"

	sleepOff = "/etc/systemd/sleep.conf.d/omarchy-sleep-disabled.conf"
)

func init() {
	// Omarchy's shell shows the screensaver and locks. These two it leaves out.
	Register(Level{ // 0 is never
		Name: "idle.dim", Unit: Seconds, Max: 3600, Step: 30, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (float64, error) { return own(h, "idle.dim", 0.0) },
		Write: func(h *Host, v float64) error { return setOwn(h, "idle.dim", v, 0) },
	})
	Register(Level{ // 0 is never
		Name: "idle.suspend", Unit: Seconds, Max: 7200, Step: 60, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			if err := canSleep(h); err != nil {
				return 0, err
			}
			return own(h, "idle.suspend", 0.0)
		},
		Write: func(h *Host, v float64) error { return setOwn(h, "idle.suspend", v, 0) },
	})
	Attend(Duty{Name: "idle.away", Follows: []string{"idle.dim", "idle.suspend"}, Run: watchForAway})
}

func canSleep(h *Host) error {
	if h.Exists(sleepOff) {
		return Absent("Omarchy has turned sleep off on this machine")
	}
	if states, err := h.Text("/sys/power/state"); err != nil {
		return err
	} else if strings.TrimSpace(states) == "" {
		return Absent("this machine can't sleep")
	}
	return nil
}

// own reads a setting that only atmosd knows.
func own[T any](h *Host, name string, usual T) (T, error) {
	text, err := h.Text(h.Home(ownSettings))
	if err != nil || text == "" {
		return usual, err
	}
	var all map[string]json.RawMessage
	if err := json.Unmarshal([]byte(text), &all); err != nil {
		return usual, fmt.Errorf("%s: %w", ownSettings, err)
	}
	if all[name] == nil {
		return usual, nil
	}
	v := usual
	if err := json.Unmarshal(all[name], &v); err != nil {
		return usual, fmt.Errorf("%s: %s: %w", ownSettings, name, err)
	}
	return v, nil
}

// setOwn leaves out what is as usual, and the file when nothing is left.
func setOwn[T comparable](h *Host, name string, v, usual T) error {
	return h.Edit(h.Home(ownSettings), func(text string) (string, error) {
		all := map[string]any{}
		if text != "" {
			if err := json.Unmarshal([]byte(text), &all); err != nil {
				return "", fmt.Errorf("%s: %w", ownSettings, err)
			}
		}
		if all[name] = v; v == usual {
			delete(all, name)
		}
		if len(all) == 0 {
			return "", nil
		}
		out, err := json.MarshalIndent(all, "", "  ")
		return string(out) + "\n", err
	})
}

const (
	// quietFor is after how long without input the compositor says so. The times count from the
	// last input, so none can be shorter.
	quietFor = 5 * time.Second
	// askAgain is how often to ask whether a program or the user keeps the computer awake. That
	// counts as somebody being there, or it would suspend right when a film ends.
	askAgain = 30 * time.Second
	// dimTo is how bright a dimmed screen is, in percent.
	dimTo = 10
)

func watchForAway(ctx context.Context, h *Host) error {
	d := &desk{h: h}
	d.recover()
	var times [2]time.Duration
	for i, name := range []string{"idle.dim", "idle.suspend"} {
		if v, err := h.Value(name); err == nil {
			times[i] = time.Duration(v.(float64)) * time.Second
		}
	}
	if times == [2]time.Duration{} {
		return nil
	}
	quiet := make(chan bool)
	gone := make(chan error, 1)
	ctx, stop := context.WithCancel(ctx)
	defer stop()
	go func() {
		defer stop()
		gone <- idle.Watch(ctx, compositor(h), quietFor, func(is bool) {
			select {
			case quiet <- is:
			case <-ctx.Done():
			}
		})
	}()
	away{dim: times[0], suspend: times[1]}.run(ctx, quiet, d)
	stop()
	return <-gone
}

func compositor(h *Host) string {
	set := map[string]string{}
	for _, line := range h.Environment() {
		name, value, _ := strings.Cut(line, "=")
		set[name] = value
	}
	if strings.HasPrefix(set["WAYLAND_DISPLAY"], "/") {
		return set["WAYLAND_DISPLAY"]
	}
	return set["XDG_RUNTIME_DIR"] + "/" + set["WAYLAND_DISPLAY"]
}

// away dims and suspends after these times without input. 0 is never.
type away struct{ dim, suspend time.Duration }

// surroundings is what away needs from the desktop.
type surroundings interface {
	// keptAwake is whether the user or a program wants the computer to stay on.
	keptAwake() bool
	// selfMade is whether the desktop itself just did something that counts as input.
	selfMade() bool
	darken()
	brighten()
	sleep()
}

func (a away) run(ctx context.Context, quiet <-chan bool, d surroundings) {
	v := vigil{away: a, d: d}
	defer v.back()
	timer := time.NewTimer(time.Hour)
	defer timer.Stop()
	for {
		act, due := v.next()
		timer.Reset(time.Hour)
		if act != nil {
			timer.Reset(time.Until(due))
		}
		select {
		case <-ctx.Done():
			return
		case <-timer.C:
			if act != nil {
				act()
			}
		case is := <-quiet:
			v.heard(is)
		}
	}
}

// vigil is what has happened while it runs.
type vigil struct {
	away
	d      surroundings
	since  time.Time // when somebody was last there, or zero while they are
	asked  time.Time // when it was last asked whether something keeps it awake
	doubt  time.Time // when input that may not have been any counts after all
	dimmed bool
}

// back is when somebody is there again.
func (v *vigil) back() {
	v.since, v.doubt = time.Time{}, time.Time{}
	if v.dimmed {
		v.d.brighten()
	}
	v.dimmed = false
}

// next is what to do if nothing happens until then, or nil.
func (v *vigil) next() (act func(), due time.Time) {
	switch {
	case !v.doubt.IsZero():
		return v.back, v.doubt
	case v.since.IsZero():
		return nil, time.Time{}
	}
	if v.dim > 0 && !v.dimmed {
		act, due = v.unlessKept(func() { v.dimmed = true; v.d.darken() }), v.since.Add(v.dim)
	}
	if at := v.since.Add(v.suspend); v.suspend > 0 && (act == nil || at.Before(due)) {
		// When it wakes up with nobody there, the time starts again.
		act, due = v.unlessKept(func() { v.d.sleep(); v.since = time.Now() }), at
	}
	if at := v.asked.Add(askAgain); act != nil && at.Before(due) {
		act, due = v.unlessKept(func() {}), at
	}
	return act, due
}

// unlessKept starts the time again instead if the computer is to stay on.
func (v *vigil) unlessKept(do func()) func() {
	return func() {
		if v.asked = time.Now(); v.d.keptAwake() {
			v.since = v.asked
			return
		}
		do()
	}
}

// heard is that it has been quiet for a while, or no longer is.
func (v *vigil) heard(quiet bool) {
	switch {
	case quiet:
		if v.doubt = (time.Time{}); v.since.IsZero() {
			v.since, v.asked = time.Now().Add(-quietFor), time.Now()
		}
	case v.since.IsZero():
	// Starting the screensaver or locking can look like input. If it was only that, it is
	// quiet again a moment later.
	case time.Since(v.since) >= askAgain && v.d.selfMade():
		v.doubt = time.Now().Add(quietFor + 2*time.Second)
	default:
		v.back()
	}
}

// desk is the real desktop.
type desk struct {
	h *Host
	// were is what each dimmed screen goes back to.
	were map[string]dimming
}

type dimming struct{ Was, To int }

// idleState is what Omarchy's shell says about its own times.
type idleState struct {
	Enabled bool `json:"enabled"`
	Timers  struct {
		Grace bool `json:"screensaverLaunchGrace"`
	} `json:"timers"`
	LastEvent   string `json:"lastEvent"`
	LastEventAt string `json:"lastEventAt"`
}

func (d *desk) state() (s idleState, err error) {
	said, err := d.h.Fresh().Command("omarchy-shell", "idle", "status")
	if err == nil {
		err = json.Unmarshal([]byte(said), &s)
	}
	return s, err
}

func (d *desk) keptAwake() bool {
	s, err := d.state()
	if err != nil {
		return d.h.Exists(d.h.Home(omarchyState + "indicators/stay-awake"))
	}
	return !s.Enabled
}

func (d *desk) selfMade() bool {
	s, err := d.state()
	locking := strings.HasPrefix(s.LastEvent, "process-") && strings.Contains(s.LastEvent, ": lock")
	at, _ := time.Parse(time.RFC3339, s.LastEventAt)
	return err == nil && (s.Timers.Grace || locking && d.h.Fresh().Now.Sub(at) < 3*time.Second)
}

func (d *desk) sleep() {
	// A program that holds a lock against sleeping, such as an update, wins.
	if _, err := d.h.Fresh().Do(Do{Name: "systemctl", Args: []string{"suspend", "--check-inhibitors=yes"}}); err != nil {
		fmt.Fprintln(os.Stderr, "atmosd: suspend:", err)
	}
}

func (d *desk) darken() {
	h := d.h.Fresh()
	var screens []struct {
		Name     string `json:"name"`
		Disabled bool   `json:"disabled"`
	}
	if err := h.Hyprland("monitors", &screens); err != nil {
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
