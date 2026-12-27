package metrics

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "power.hibernation", Read: hibernation})
	Register(Fact{Name: "power.hibernation_space", Read: hibernationSpace, Without: "None"})
	Offer(Action{Name: "power.set_up_hibernation", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-hibernation-setup")
	}})
	Offer(Action{Name: "power.remove_hibernation", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-hibernation-remove")
	}})
}

// available is what is said of what this machine can do. What it can't has a reason.
const available = "Available"

// hibernation is whether the machine can hibernate, as Omarchy finds out for its own menu.
func hibernation(h *Host) (string, error) {
	if err := canSleep(h); err != nil {
		return "", err
	}
	// Such as while the kernel is locked down. Then there is no use in setting it up.
	if states, err := h.Text("/sys/power/state"); err == nil && !slices.Contains(strings.Fields(states), "disk") {
		return "", Absent("the kernel doesn't allow hibernation")
	}
	if _, err := h.Command("omarchy-hibernation-available"); err != nil {
		return "", Mendable("hibernation", "hibernation is not set up", Back("power.set_up_hibernation", nil))
	}
	return available, nil
}

// hibernationFile is where Omarchy has the machine write its memory, and as large as that.
const hibernationFile = "/swap/swapfile"

// hibernationSpace is how much of the drive hibernation takes, if any, whether or not the machine ever does.
func hibernationSpace(h *Host) (string, error) {
	swaps, err := h.Text("/proc/swaps")
	if err != nil {
		return "", err
	}
	for line := range strings.Lines(swaps) {
		if f := strings.Fields(line); len(f) > 2 && f[0] == hibernationFile {
			kib, err := strconv.ParseFloat(f[2], 64)
			if err != nil {
				return "", fmt.Errorf("/proc/swaps: %w", err)
			}
			return stored(kib * 1024), nil
		}
	}
	// Such as when setting it up was stopped halfway.
	if h.Exists(hibernationFile) {
		return "Not in use", nil
	}
	return "", nil
}
