package metrics

import (
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "security.firewall", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			text, err := h.File("/etc/ufw/ufw.conf")
			return strings.Contains(string(text), "\nENABLED=yes"), err
		},
		Write: func(h *Host, on bool) error {
			if on {
				return h.Admin("ufw", "--force", "enable")
			}
			return h.Admin("ufw", "disable")
		},
	})
	Register(Toggle{
		Name: "security.passwordless_sudo", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			// It answers with its exit status, and prints when it ends. It asks sudo, which takes a while and
			// can only say something else after its rules have changed: also when time is up, a rule goes.
			return h.AgreesWhile(h.SignOf("/etc/sudoers", "/etc/sudoers.d"), "omarchy-sudo-passwordless", "--active"), nil
		},
	})
	Register(Toggle{
		Name: "security.passwordless_docker", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if !h.Has("docker") {
				return false, Absent("Docker is not installed")
			}
			groups, err := groups(h)
			return slices.Contains(groups, "docker"), err
		},
	})
	for name, command := range map[string]string{
		"security.allow_docker":         "omarchy-setup-security-sudoless-docker",
		"security.restrict_docker":      "omarchy-remove-security-sudoless-docker",
		"security.set_up_fingerprint":   "omarchy-setup-security-fingerprint",
		"security.set_up_key":           "omarchy-setup-security-fido2",
		"security.remove_fingerprint":   "omarchy-remove-security-fingerprint",
		"security.remove_key":           "omarchy-remove-security-fido2",
		"security.set_up_ssh":           "omarchy-setup-security-sshd",
		"security.passwordless_minutes": "omarchy-sudo-passwordless 15",
		// The first asks for how long. Told only its name again, it would turn it off, or ask anew if it is off by now.
		"security.allow_passwordless_start": "omarchy-setup-security-passwordless-login",
		"security.stop_passwordless_start":  "omarchy-setup-security-passwordless-login --disable",
	} {
		Offer(Action{Name: name, Run: func(h *Host, _ Args) (string, error) {
			return "Continue in the terminal window that opens.", inTerminal(h, command)
		}})
	}
	Register(Text{
		Name: "security.fingerprint", On: Every(time.Minute), Keep: NoHistory, Without: "Not set up",
		Read: func(h *Host) (string, error) {
			if _, err := h.Command("omarchy-hw-fingerprint"); err != nil {
				return "", Lacks("fingerprint reader")
			}
			return pamState(h, "pam_fprintd")
		},
	})
	Register(Text{
		Name: "security.key", On: Every(time.Minute), Keep: NoHistory, Without: "Not set up",
		Read: func(h *Host) (string, error) { return pamState(h, "pam_u2f") },
	})
}

// pamState is whether a way to prove who you are is set up for sudo.
func pamState(h *Host, module string) (string, error) {
	text, err := h.Text("/etc/pam.d/sudo")
	return either(strings.Contains(text, module), "Ready", ""), err
}
