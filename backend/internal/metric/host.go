package metric

import (
	"context"
	"os"
	"os/user"
	"path/filepath"
	"strconv"
	"sync"
	"time"
)

// Host is the machine as one round of callbacks sees it. A file, command or service is asked once
// per round however many metrics use it, so they all describe the same moment.
//
// Under a root other than "", which is for tests, nothing real is reached: commands answer from
// commands/ and services from dbus/ inside it.
type Host struct {
	Now    time.Time
	root   string
	bus    *bus
	engine *Engine
	// restoring is that an action undoes a change, or makes one again.
	restoring bool
	// former is that of the Step that it does.
	former string
	// missed is what an action couldn't change: see Miss.
	missed misses
	// would is what it only says that it would change: see WouldChange.
	would []string
	// until ends the commands of a duty with it. nil is never.
	until context.Context

	mu      sync.Mutex
	answers map[string]*answer
}

// NewHost starts a round. Paths are read under root.
func NewHost(root string, now time.Time) *Host {
	if root != "" {
		if abs, err := filepath.Abs(root); err == nil {
			root = abs
		}
	}
	return &Host{Now: now, root: root, answers: map[string]*answer{}}
}

// Fresh is the same machine a moment later: what was asked before is asked again.
func (h *Host) Fresh() *Host {
	return &Host{
		Now: time.Now(), root: h.root, bus: h.bus, engine: h.engine, restoring: h.restoring, former: h.former, until: h.until,
		answers: map[string]*answer{},
	}
}

// User is whose session this is. Of the one of a made-up machine only the number is known.
func (h *Host) User() user.User {
	if h.Pretending() {
		return user.User{Uid: "1000"}
	}
	if u, err := user.Current(); err == nil {
		return *u
	}
	return user.User{Uid: strconv.Itoa(os.Getuid())}
}

// Lasting is the same machine for what a duty still has to do when it ends.
func (h *Host) Lasting() *Host {
	out := h.Fresh()
	out.until = nil
	return out
}

// Restoring is whether an action undoes a change, or makes one again. What it is given was there before, and may
// be something that isn't offered any more.
func (h *Host) Restoring() bool { return h.restoring }

// Former is what the action left in its Step for this, or "".
func (h *Host) Former() string { return h.former }
