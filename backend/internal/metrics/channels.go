package metrics

import (
	"fmt"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// channels are where Omarchy's releases come from, the most tested first. There is one more, dev, which links a
// checkout of its source: that is for who works on Omarchy, and only told where it is in use.
var channels = []string{"stable", "rc", "edge"}

func init() {
	Register(Table{
		Name: "system.channels", On: Every(10 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), FlagColumn("on")},
		Read: func(h *Host) ([]Row, error) {
			now, err := channel(h)
			if err != nil {
				return nil, err
			}
			all := channels
			if now == "dev" {
				all = append(slices.Clone(all), now)
			}
			var rows []Row
			for _, id := range all {
				rows = append(rows, Row{"id": id, "on": id == now})
			}
			return rows, nil
		},
	})
	// It moves every package to the versions of that channel, older ones too, and updates.
	Offer(Action{Name: "system.set_channel", Takes: []Column{TextColumn("channel")}, Run: func(h *Host, a Args) (string, error) {
		to := a.Text("channel")
		if !slices.Contains(channels, to) {
			return "", fmt.Errorf("there is no update channel called %q", to)
		}
		if now, err := channel(h); err != nil {
			return "", err
		} else if now == to {
			return "", fmt.Errorf("this machine is on that update channel already")
		}
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-channel-set "+to)
	}})
}

func channel(h *Host) (string, error) {
	// It goes by these, and by which of Omarchy's packages are installed.
	sign := h.SignOf("/etc/pacman.conf", "/etc/pacman.d/mirrorlist", "/etc/omarchy.conf", "/var/lib/pacman/local")
	out, err := h.CommandWhile(sign, "omarchy-channel-current")
	return strings.TrimSpace(out), err
}
