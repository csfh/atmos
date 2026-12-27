package metrics

import (
	"errors"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// readyTailscale starts the service of Tailscale if it has to be. It says what comes first where it can't connect yet.
func readyTailscale(h *Host) (string, error) {
	state, err := tailscaleState(h)
	if err != nil && tailscaleStopped(h) {
		if err := asking(h, "systemctl", "start", tailscaled); err != nil {
			return "", err
		}
		state, _ = tailscaleState(h.Fresh())
	}
	switch state {
	case "NeedsLogin":
		// It would wait for somebody to open the address that it prints.
		return goesOn, inTerminal(h, "sudo tailscale up")
	case "NeedsMachineAuth":
		return "", errors.New("this machine has to be approved first, in the admin console of Tailscale")
	}
	return "", nil
}

func tailscaleState(h *Host) (string, error) {
	var tailscale struct{ BackendState string }
	err := askJSON(h, &tailscale, "tailscale", "status", "--json", "--peers=false")
	return tailscale.BackendState, err
}

const tailscaled = "tailscaled.service"

// tailscaleStopped is whether it says nothing because its service isn't running.
func tailscaleStopped(h *Host) bool {
	state, err := unitProperty(h, tailscaled, "ActiveState")
	return err == nil && state != "active"
}
