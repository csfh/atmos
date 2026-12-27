package metrics

import (
	_ "embed"
	"errors"
	"fmt"
	"path/filepath"
	"regexp"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// updateScript does the work of the service. It also sets that up, and removes all of it.
const updateScript = "/usr/local/lib/atmos-update"

//go:embed atmos-update.sh
var updateText string

func init() {
	// For who wants to start updates, but not to look for them.
	Register(Toggle{
		Name: "system.update_reminder", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			return h.Exists(h.Home(userUnits + "timers.target.wants/" + reminder + ".timer")), nil
		},
		Write: remindOfUpdates,
	})
	Offer(Action{Name: "system.update", Run: func(h *Host, _ Args) (string, error) {
		return "The update runs in a terminal window.", inTerminal(h, "omarchy-update")
	}})
	Offer(Action{Name: "system.snapshot", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-snapshot create")
	}})
	// With either boot loader it lists the snapshots, asks before it restores one, and keeps the system as it is.
	Offer(Action{Name: "system.restore_snapshot", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-snapshot restore")
	}})
	// Omarchy has no unattended updates, because each one asks for the password. With this it is
	// asked for once, to allow all of them.
	Register(Toggle{
		Name: "system.automatic_updates", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			return h.Exists("/etc/systemd/system/timers.target.wants/atmos-update.timer"), nil
		},
		Write: updateByItself,
	})
}

var userName = regexp.MustCompile(`^[a-z_][a-z0-9_-]*$`)

func updateByItself(h *Host, on bool) error {
	if !on {
		return unnamed(h.Admin(updateScript, "remove"), filepath.Base(updateScript))
	}
	if !h.Has("checkupdates") {
		return errors.New("checkupdates, from pacman-contrib, is not installed")
	}
	account, err := passwd(h)
	if err != nil {
		return err
	}
	if !userName.MatchString(account[0]) {
		return fmt.Errorf("%q is not a name a service can run as", account[0])
	}
	const setUp = `mkdir -p "${1%/*}" && cat > "$1" && chmod 755 "$1" && "$1" install "$2"`
	return asRoot(h, setUp, updateText, updateScript, account[0])
}

const (
	userUnits = ".config/systemd/user/"
	reminder  = "atmos-updates"
)

// It looks where Atmos does, as only one can look at a time where Omarchy's bar looks, and takes turns with it.
// There may be no network yet, so it tries for an hour.
const reminderService = `# Written by Atmos.
[Unit]
Description=Tell when updates are ready

[Service]
Type=oneshot
ExecStart=/bin/sh -c '\
  export CHECKUPDATES_DB="%h/.cache/atmos/updates"; \
  mkdir -p "$$CHECKUPDATES_DB"; \
  for try in 1 2 3 4 5 6 7 8 9 10 11 12; do \
    found=$$(flock -o "$$CHECKUPDATES_DB" checkupdates --nocolor); \
    [ $$? -eq 1 ] || break; \
    sleep 300; \
  done; \
  n=$$(echo "$$found" | grep -c .); \
  case $$n in 0) exit 0 ;; 1) what="1 package" ;; *) what="$$n packages" ;; esac; \
  notify-send --app-name=Atmos "Updates are ready" "$$what can be updated. Open Atmos or run omarchy update."'
`

const reminderTimer = `# Written by Atmos.
[Unit]
Description=Look for updates every day

[Timer]
OnCalendar=daily
Persistent=true
RandomizedDelaySec=1h

[Install]
WantedBy=timers.target
`

func remindOfUpdates(h *Host, on bool) error {
	unit := reminder + ".timer"
	if !on {
		if err := h.Run("systemctl", "--user", "disable", "--now", unit); err != nil {
			return err
		}
	}
	for file, text := range map[string]string{unit: reminderTimer, reminder + ".service": reminderService} {
		if !on {
			text = ""
		}
		if err := h.Edit(h.Home(userUnits+file), func(string) (string, error) { return text, nil }); err != nil {
			return err
		}
	}
	if err := h.Run("systemctl", "--user", "daemon-reload"); err != nil || !on {
		return err
	}
	return h.Run("systemctl", "--user", "enable", "--now", unit)
}
