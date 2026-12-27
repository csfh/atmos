package metric

import (
	"errors"
	"io/fs"
	"maps"
	"slices"
	"syscall"
	"time"
)

// State is how the last reading of a metric went.
type State string

const (
	// OK: the values were read at At.
	OK State = "ok"
	// Pending: nothing has been read yet.
	Pending State = "pending"
	// Stale: the last reading failed; the values are the good ones from At.
	Stale State = "stale"
	// Unavailable: this machine doesn't have it.
	Unavailable State = "unavailable"
	// Denied: atmosd isn't allowed to read it.
	Denied State = "denied"
	// Failed: reading it went wrong, and no earlier value exists.
	Failed State = "failed"
)

// Reading is the answer for one metric. Values and Rows are only set when they were really read:
// a failure never comes with a made-up value.
type Reading struct {
	Name   string `json:"name"`
	State  State  `json:"state"`
	Reason string `json:"reason,omitempty"`
	// Lacks is the thing that isn't there, for one that is unavailable, and Mend the action that would help.
	Lacks string `json:"lacks,omitempty"`
	Mend  *Step  `json:"mend,omitempty"`
	// At is when it was read, in Unix milliseconds.
	At     int64  `json:"at,omitempty"`
	Values Values `json:"values,omitzero"`
	// Rows is a Table's. It is empty, not missing, when there are none.
	Rows []Row `json:"rows,omitzero"`
	// Options is what a Choice that finds its options can be now.
	Options []Option `json:"options,omitempty"`
}

type outcome struct {
	sample
	err error
}

// after is the reading that follows last. Values are never changed once delivered.
func after(last Reading, at time.Time, o outcome) Reading {
	if o.err == nil {
		return Reading{Name: last.Name, State: OK, At: at.UnixMilli(), Values: maps.Clone(o.values), Rows: o.rows, Options: o.options}
	}
	next := last
	next.State, next.Reason, next.Lacks, next.Mend = stateOf(o.err), Why(o.err), "", nil
	if missing := (*absent)(nil); errors.As(o.err, &missing) {
		next.Lacks, next.Mend = missing.lacks, missing.mend
	}
	if last.At != 0 {
		next.State = Stale
	}
	return next
}

// Code sorts an error for a client the way a reading's State does, and tells what was called off, and what was asked for
// in a way that can't work.
func Code(err error) string {
	var bad misasked
	hindered := slices.ContainsFunc(inTheWay, func(why error) bool { return errors.Is(err, why) })
	switch {
	case errors.Is(err, ErrDismissed):
		return "dismissed"
	case errors.As(err, &bad), Subject(err) != "" && !hindered:
		return "bad_request"
	}
	return string(stateOf(err))
}

// inTheWay is what is wrong with the machine, whatever an error is about.
var inTheWay = []error{fs.ErrPermission, syscall.ENOSPC, syscall.EDQUOT, syscall.EROFS, syscall.EIO}

func stateOf(err error) State {
	var missing *absent
	switch {
	case errors.Is(err, fs.ErrNotExist), errors.As(err, &missing):
		return Unavailable
	case errors.Is(err, fs.ErrPermission):
		return Denied
	}
	return Failed
}
