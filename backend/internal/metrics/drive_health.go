package metrics

import (
	"encoding/json"
	"fmt"
	"math"
	"path"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// What a drive says of itself.
const (
	healthGood    = "Good"
	healthFailing = "Failing"
	healthHot     = "Too hot"
	healthUnknown = "Health unknown"
)

// nvmeHealth is what an NVMe drive warns of. Heat passes, and is no reason to replace it.
func nvmeHealth(warnings []any) (health, because string) {
	var why []string
	hot := false
	for _, w := range warnings {
		switch w {
		case "temperature":
			hot = true
		case "spare":
			why = append(why, "its spare space is used up")
		case "degraded":
			why = append(why, "it has had many errors")
		case "readonly":
			why = append(why, "nothing can be written to it")
		case "volatile_mem":
			why = append(why, "it may lose data when the power goes")
		default:
			why = append(why, strings.ReplaceAll(fmt.Sprint(w), "_", " "))
		}
	}
	switch {
	case len(why) > 0:
		return healthFailing, strings.Join(why, ", ")
	case hot:
		return healthHot, ""
	}
	return healthGood, ""
}

func nvmeRow(said map[string]any) Row {
	warnings, _ := said["SmartCriticalWarning"].([]any)
	health, why := nvmeHealth(warnings)
	row := Row{"health": health}
	say(row, "why", why)
	if v, ok := said["SmartPowerOnHours"].(float64); ok && v > 0 {
		row["hours"] = v
	}
	return withTemperature(row, said)
}

func ataRow(said map[string]any) Row {
	row := Row{"health": healthGood}
	if said["SmartFailing"] == true {
		row["health"] = healthFailing
	}
	if v, ok := said["SmartPowerOnSeconds"].(float64); ok && v > 0 {
		row["hours"] = math.Round(v / 3600)
	}
	return withTemperature(row, said)
}

// withTemperature adds how warm a drive is. UDisks says it in Kelvin, and 0 where it doesn't know.
func withTemperature(row Row, said map[string]any) Row {
	if v, ok := said["SmartTemperature"].(float64); ok && v > 0 {
		row["temperature"] = round(v-273.15, 1)
	}
	return row
}

// diskHealth is what the drives say of themselves, by their name in /dev.
func diskHealth(h *Host) map[string]Row {
	objects, err := h.ObjectsAt(udisks, "/org/freedesktop/UDisks2")
	if err != nil {
		return nil
	}
	out := map[string]Row{}
	for at, interfaces := range objects {
		block := interfaces["org.freedesktop.UDisks2.Block"]
		if block == nil {
			continue
		}
		drive, _ := block["Drive"].(string)
		about := objects[drive]
		row := Row{}
		if nvme := about["org.freedesktop.UDisks2.NVMe.Controller"]; nvme != nil {
			row = nvmeRow(nvme)
			if v, ok := lifetimeWritten(h, drive); ok {
				row["written"] = v
			}
		}
		if ata := about["org.freedesktop.UDisks2.Drive.Ata"]; ata != nil && ata["SmartSupported"] == true {
			row = ataRow(ata)
		}
		out[path.Base(at)] = row
	}
	return out
}

// lifetimeWritten is how much an NVMe drive has been given to write in its life. It says so only when asked, which is once
// an hour.
func lifetimeWritten(h *Host, drive string) (float64, bool) {
	out, err := h.CommandWhile(h.Now.Format("2006-01-02 15"), "busctl", "--json=short", "call", "org.freedesktop.UDisks2", drive,
		"org.freedesktop.UDisks2.NVMe.Controller", "SmartGetAttributes", "a{sv}", "0")
	if err != nil {
		return 0, false
	}
	var said struct {
		Data []struct {
			Total struct{ Data float64 } `json:"total_data_written"`
		}
	}
	if json.Unmarshal([]byte(out), &said) != nil || len(said.Data) == 0 || said.Data[0].Total.Data <= 0 {
		return 0, false
	}
	return said.Data[0].Total.Data, true
}
