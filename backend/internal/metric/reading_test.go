package metric

import (
	"errors"
	"fmt"
	"io/fs"
	"syscall"
	"testing"
	"time"
)

func TestAfterNeverInventsAValue(t *testing.T) {
	at := time.UnixMilli(5000)
	pending := Reading{Name: "a.b", State: Pending}
	for want, err := range map[State]error{
		Unavailable: &fs.PathError{Err: fs.ErrNotExist}, Denied: &fs.PathError{Err: fs.ErrPermission}, Failed: errors.New("odd"),
	} {
		if r := after(pending, at, outcome{err: err}); r.State != want || r.Values != nil || r.Reason == "" || r.At != 0 {
			t.Errorf("%v gave %+v", err, r)
		}
	}
	good := after(pending, at, outcome{sample: sample{values: Values{"": 4.0}}})
	if r := after(pending, at, outcome{err: Absent("none here")}); r.State != Unavailable || r.Reason != "none here" {
		t.Errorf("absent gave %+v", r)
	}
	r := after(good, at.Add(time.Second), outcome{err: errors.New("odd")})
	if r.State != Stale || r.Values[""] != 4.0 || r.At != 5000 || r.Reason != "odd" {
		t.Errorf("a failure after a value gave %+v", r)
	}
	if r := after(r, at.Add(2*time.Second), outcome{sample: sample{values: Values{"": 5.0}}}); r.State != OK || r.Reason != "" {
		t.Errorf("recovering gave %+v", r)
	}
}

func TestACodeTellsWhoseFaultItIs(t *testing.T) {
	for want, err := range map[string]error{
		"dismissed": fmt.Errorf("sh: %w", ErrDismissed), "denied": ErrNotAllowed, "failed": errors.New("no"),
		"bad_request": About("file", errors.New("not a picture")),
	} {
		if got := Code(err); got != want {
			t.Errorf("%v is %q, not %q", err, got, want)
		}
	}
	// What was asked for was right, and the machine is what is in the way.
	full := About("file", &fs.PathError{Op: "write", Path: "/a", Err: syscall.ENOSPC})
	locked := About("file", &fs.PathError{Op: "open", Path: "/a", Err: syscall.EACCES})
	gone := About("file", &fs.PathError{Op: "open", Path: "/a", Err: syscall.ENOENT})
	if Code(full) != "failed" || Code(locked) != "denied" || Code(gone) != "bad_request" {
		t.Error(Code(full), Code(locked), Code(gone))
	}
}
