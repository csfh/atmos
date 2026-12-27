package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// For who wants to start updates, but not to look for them.
	Register(Toggle{
		Name: "system.update_reminder", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			return h.Exists(h.Home(userUnits + "timers.target.wants/" + reminder + ".timer")), nil
		},
		Write: remindOfUpdates,
	})
}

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

const (
	userUnits = ".config/systemd/user/"
	reminder  = "atmos-updates"
)
