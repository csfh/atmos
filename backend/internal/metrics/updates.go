package metrics

import (
	_ "embed"
	"errors"
	"fmt"
	"path/filepath"
	"regexp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// updateScript does the work of the service, and removes all of it.
const updateScript = "/usr/local/lib/atmos-update"

//go:embed atmos-update.sh
var updateText string

const updateService = `# Written by Atmos.
[Unit]
Description=Update Omarchy by itself
After=network-online.target

[Service]
Type=oneshot
User=%s
SupplementaryGroups=atmos-update
ExecCondition=` + updateScript + ` ready
ExecStartPre=+` + updateScript + ` allow
ExecStart=` + updateScript + ` update
ExecStopPost=+` + updateScript + ` revoke
`

const updateTimer = `# Written by Atmos.
[Unit]
Description=Update Omarchy every night

[Timer]
OnCalendar=*-*-* 04:00
Persistent=true
RandomizedDelaySec=30min

[Install]
WantedBy=timers.target
`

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
		return byAdmin(h.Admin(updateScript, "remove"))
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
	_, err = h.Do(Do{Name: "sh", Args: []string{"-s"}, Input: setUpUpdates(account[0]), Admin: true})
	return byAdmin(err)
}

func setUpUpdates(user string) string {
	var out strings.Builder
	out.WriteString("set -e\ngetent group atmos-update >/dev/null || groupadd --system atmos-update\nmkdir -p /usr/local/lib\n")
	for _, file := range []struct{ path, mode, text string }{
		{updateScript, "755", updateText},
		{"/etc/systemd/system/atmos-update.service", "644", fmt.Sprintf(updateService, user)},
		{"/etc/systemd/system/atmos-update.timer", "644", updateTimer},
	} {
		fmt.Fprintf(&out, "cat >%s <<'END_OF_FILE'\n%sEND_OF_FILE\nchmod %s %[1]s\n", file.path, file.text, file.mode)
	}
	out.WriteString("systemctl daemon-reload\nsystemctl enable --now --quiet atmos-update.timer\n")
	return out.String()
}

// byAdmin leaves out the program that ran as root, which is only our way to do it.
func byAdmin(err error) error {
	if err == nil {
		return nil
	}
	for _, name := range []string{"sh", filepath.Base(updateScript)} {
		if said, ok := strings.CutPrefix(err.Error(), name+": "); ok {
			return errors.New(said)
		}
	}
	return err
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
