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
