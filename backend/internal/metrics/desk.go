package metrics

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// desk is the real desktop.
type desk struct {
	h *Host
	// were is what each dimmed screen goes back to.
	were map[string]dimming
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

// idleState is what Omarchy's shell says about its own times.
type idleState struct {
	Enabled bool `json:"enabled"`
	Timers  struct {
		Grace bool `json:"screensaverLaunchGrace"`
	} `json:"timers"`
	LastEvent   string `json:"lastEvent"`
	LastEventAt string `json:"lastEventAt"`
}
