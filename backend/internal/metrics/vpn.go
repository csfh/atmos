package metrics

import (
	"errors"
	"regexp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// Tailscale tells nobody when it is switched.
	Register(Table{
		Name: "network.vpns", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("kind"), FlagColumn("on"), TextColumn("needs").Optional()},
		Read:    vpns,
	})
	Offer(Action{Name: "network.vpn", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Table: "network.vpns", Changes: flips("network.vpn", "id", "on", vpns), Run: switchVPN})
}

const goesOn = "Continue in the terminal window that opens."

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

// switchVPN connects a VPN, or ends that. What has to be typed for it is asked in a terminal window: atmosd has
// none, and there may be no other program that would ask.
func switchVPN(h *Host, a Args) (string, error) {
	id, on := a.Text("id"), a.Flag("on")
	verb := map[bool]string{true: "up", false: "down"}[on]
	if id == "tailscale" {
		if on {
			if said, err := readyTailscale(h); said != "" || err != nil {
				return said, err
			}
		}
		_, err := h.Do(Do{Name: "tailscale", Args: []string{verb}, Within: 30 * time.Second})
		if err != nil && says(err, "access denied", "operator=", "sudo tailscale") {
			// Only the administrator may, unless Omarchy set it up.
			err = h.Admin("tailscale", verb)
		}
		return "", err
	}
	_, err := h.Do(Do{Name: "nmcli", Args: []string{"connection", verb, "uuid", id}, Within: time.Minute})
	// It becomes part of a command line.
	if on && err != nil && says(err, "secrets") && uuid.MatchString(id) {
		return goesOn, inTerminal(h, "nmcli --ask connection up uuid "+id)
	}
	return "", notSwitched(err, on)
}

var uuid = regexp.MustCompile(`^[0-9a-fA-F]+(-[0-9a-fA-F]+)*$`)

// notSwitched words what NetworkManager says of a VPN for people.
func notSwitched(err error, on bool) error {
	switch {
	case err == nil, !on && says(err, "not an active connection", "no active connection"):
		return nil
	case says(err, "was not installed", "failed to find vpn plugin"):
		return errors.New("the NetworkManager plugin for this kind of VPN is not installed")
	case says(err, "base network connection", "base connection", "base device"):
		return errors.New("a VPN needs a network connection. Connect to a network first")
	case on && says(err, "timed out", "timeout expired", "did not answer", "did not start in time"):
		return errors.New("the VPN server didn't respond")
	case says(err, "invalid configuration"):
		return errors.New("the settings of this VPN are not valid")
	case says(err, "stopped unexpectedly", "failed to start"):
		return errors.New("the VPN program stopped. Its settings may be wrong")
	}
	return err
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

func vpns(h *Host) ([]Row, error) {
	out, err := h.Command("nmcli", "-t", "-f", "UUID,NAME,TYPE,ACTIVE", "connection", "show")
	if err != nil {
		return nil, err
	}
	var rows []Row
	for l := range strings.Lines(out) {
		if f := terse(l); len(f) == 4 && (f[2] == "vpn" || f[2] == "wireguard") {
			kind := map[string]string{"vpn": "VPN", "wireguard": "WireGuard"}[f[2]]
			rows = append(rows, Row{"id": f[0], "name": f[1], "kind": kind, "on": f[3] == "yes"})
		}
	}
	if state, err := tailscaleState(h); err == nil || h.Has("tailscale") {
		row := Row{"id": "tailscale", "name": "Tailscale", "kind": "Tailscale", "on": state == "Running"}
		needs := map[string]string{"NeedsLogin": "Not signed in", "NeedsMachineAuth": "Not approved yet"}[state]
		if err != nil && tailscaleStopped(h) {
			needs = "Not running"
		}
		if needs != "" {
			row["needs"] = needs
		}
		rows = append(rows, row)
	}
	sortRows(rows, "name", "id")
	return rows, nil
}
