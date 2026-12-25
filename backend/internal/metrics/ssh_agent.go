package metrics

import (
	"errors"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	agentSocket = "gcr-ssh-agent.socket"
	agentUnits  = "systemd/user/sockets.target.wants/" + agentSocket
	// agentFile tells programs where the agent is, from the next login on.
	agentFile = ".config/environment.d/90-gcr-ssh-agent.conf"
	agentLine = "SSH_AUTH_SOCK=$XDG_RUNTIME_DIR/gcr/ssh"
)

func init() {
	Register(Toggle{
		Name: "security.ssh_agent", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if !h.Exists("/usr/lib/systemd/user/" + agentSocket) {
				return false, Absent("GCR, which has the agent, is not installed")
			}
			// As `systemctl is-enabled` finds out.
			return h.Exists(h.Home(".config/"+agentUnits)) || h.Exists("/etc/"+agentUnits), nil
		},
		Write: func(h *Host, on bool) error {
			if on {
				return h.Run("omarchy-setup-security-ssh-agent")
			}
			return stopAgent(h)
		},
	})
}

// stopAgent takes back what Omarchy's command does, which has none for that. A file that somebody has written
// more in stays.
func stopAgent(h *Host) error {
	if err := h.Run("systemctl", "--user", "disable", "--now", agentSocket); err != nil {
		return err
	}
	var err error
	if now, _ := h.Command("systemctl", "--user", "show-environment"); strings.Contains(now, "/gcr/ssh\n") {
		err = h.Run("systemctl", "--user", "unset-environment", "SSH_AUTH_SOCK")
	}
	return errors.Join(err, h.Edit(h.Home(agentFile), func(text string) (string, error) {
		if strings.TrimSpace(text) == agentLine {
			return "", nil
		}
		return text, nil
	}))
}
