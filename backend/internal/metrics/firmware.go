package metrics

import (
	"encoding/json"
	"fmt"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "drivers.firmware", On: Every(6 * time.Hour), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("version"), TextColumn("available")},
		Read:    firmware, Within: 25 * time.Second,
	})
	Offer(Action{Name: "drivers.update_firmware", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-update-firmware")
	}})
}

// firmware lists the devices that fwupd has an update for.
func firmware(h *Host) ([]Row, error) {
	out, err := h.Slow(20*time.Second, "fwupdmgr", "get-updates", "--json")
	if err != nil {
		return nil, err
	}
	var all struct {
		Devices []struct {
			DeviceId, Name, Version string
			Releases                []struct{ Version string }
		}
	}
	if err := json.Unmarshal([]byte(out), &all); err != nil {
		return nil, fmt.Errorf("fwupdmgr: %w", err)
	}
	var rows []Row
	for _, d := range all.Devices {
		if len(d.Releases) > 0 {
			rows = append(rows, Row{"id": d.DeviceId, "name": d.Name, "version": d.Version, "available": d.Releases[0].Version})
		}
	}
	return rows, nil
}
