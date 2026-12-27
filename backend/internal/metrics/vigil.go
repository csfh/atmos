package metrics

import (
	"context"
	"time"
)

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
	known := !v.since.IsZero()
	switch {
	case quiet:
		v.doubt = time.Time{}
		if !known {
			v.since, v.asked = time.Now().Add(-quietFor), time.Now()
		}
	case known && time.Since(v.since) >= askAgain && v.d.selfMade():
		// Starting the screensaver or locking can look like input. If it was only that, it is
		// quiet again a moment later.
		v.doubt = time.Now().Add(quietFor + 2*time.Second)
	case known:
		v.back()
	}
}
