package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// A drive says what is on it, by the names in the list of disks. One with nothing in use says nothing.
func TestADriveSaysWhatItContains(t *testing.T) {
	drive := func(device string, holds []string) metric.Row {
		return metric.Row{"device": device, "model": "One", "size": 2e12, "kind": "SSD", "health": "Good",
			"alert": false, "holds": holds}
	}
	m := machinetest.Table(machinetest.MadeUp(), "disks.drives",
		drive("sda", []string{"System", "Startup files"}), drive("sdb", []string{"“data”"}), drive("sdc", []string{}))
	var got []string
	for _, e := range Drives(m) {
		got = append(got, e.Detail.String())
	}
	want := []string{"SSD · 2 TB · Contains System, Startup files", "SSD · 2 TB · Contains “data”", "SSD · 2 TB"}
	if !sameStrings(got, want) {
		t.Errorf("details %q, want %q", got, want)
	}
}

// A failing drive stands out, and says why in the words of its page.
func TestAFailingDriveStandsOut(t *testing.T) {
	said := func(health string, alert bool, why any) (string, string, bool) {
		row := metric.Row{"device": "nvme0n1", "model": "Fast One", "size": 2000.0, "kind": "NVMe SSD",
			"health": health, "alert": alert, "holds": []string{}}
		if why != nil {
			row["why"] = why
		}
		e := Drives(machinetest.Table(machinetest.MadeUp(), "disks.drives", row))[0]
		first := ""
		if len(e.Detail) > 0 {
			first = e.Detail[0]
		}
		return e.Value, first, e.Alert
	}
	type got struct {
		value, detail string
		alert         bool
	}
	check := func(name string, value, detail string, alert bool, want got) {
		t.Helper()
		if (got{value, detail, alert}) != want {
			t.Errorf("%s: got %q %q %v, want %v", name, value, detail, alert, want)
		}
	}
	v, d, a := said("Good", false, nil)
	check("good", v, d, a, got{"Good", "NVMe SSD", false})
	v, d, a = said("Failing", true, nil)
	check("failing", v, d, a, got{"Failing", "NVMe SSD", true})
	v, d, a = said("Failing", true, "its spare space is used up")
	check("why", v, d, a, got{"Failing", "Its spare space is used up", true})
}
