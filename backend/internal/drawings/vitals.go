package drawings

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Overview are the vitals where nothing else is said about the machine: each leads to more about it.
func Overview(m machine.Machine) any {
	chart := func(name string) *view.Place { return &view.Place{Page: "monitor", Key: "chart " + name} }
	all := []Vital{processor(m), memoryInUse(m), third(m, true)}
	all[0].Leads, all[1].Leads = chart("cpu.usage"), chart("memory.usage")
	return all
}

// Vitals are those above all that there is to say about them.
func Vitals(m machine.Machine) any {
	last := third(m, false)
	last.Leads = nil
	return []Vital{processor(m), memoryInUse(m), last}
}

func processor(m machine.Machine) Vital {
	load := "Load " + shown(m, "system.load")
	// What it runs on, or at least by how much it is measured.
	says := []string{load + " · " + shown(m, "hardware.threads")}
	if threads, ok := m.Number("cpu.threads"); ok {
		says = append(says, fmt.Sprintf("%s · %v threads", load, threads))
	}
	return Vital{
		Label: "Processor", Value: read(m, "cpu.usage"), Captions: captions(m, "cpu.usage", append(says, load)...),
		Recent: recently("Recent processor usage", m.Recent["cpu.usage"]),
	}
}

func memoryInUse(m machine.Machine) Vital {
	// Its share is right above it.
	total := "of " + shown(m, "memory.total")
	return Vital{
		Label: "Memory", Value: read(m, "memory.usage"),
		Captions: captions(m, "memory.usage", shown(m, "memory.used")+" "+total, total),
		Meter:    &view.Meter{Label: "Memory in use", Level: share(m, "memory.usage")},
	}
}

// third is how full the battery is, or on a machine without one how much room there is or how long it has been on.
func third(m machine.Machine, home bool) Vital {
	due, decided := RestartDue(m)
	// Home has room for one of the two, and that of the disk says nothing once the machine should be restarted.
	disk := home && !(decided && due)
	_, charged := m.Number("battery.charge")
	switch {
	case pending(m, "battery.charge") || !charged && disk && pending(m, "system.restart_needed", "disks.mounted"):
		return Vital{Value: Said{Reading: true}}
	case charged:
		return battery(m)
	}
	if home := homeDisk(m); disk && home != nil {
		return room(home)
	}
	says := "Since startup"
	if decided {
		says = map[bool]string{true: "Restart needed", false: "No restart needed"}[due]
	}
	out := Vital{Label: "Uptime", Value: read(m, "system.uptime"), Leads: &view.Place{Page: "system"}}
	if !pending(m, "system.restart_needed") {
		out.Captions = captions(m, "system.uptime", says)
	}
	return out
}

func battery(m machine.Machine) Vital {
	return Vital{
		Label: "Battery", Value: read(m, "battery.charge"), Captions: captions(m, "battery.charge", charging(m)...),
		Meter: Charge(m),
		Leads: &view.Place{Page: "power"},
	}
}

// Charge is how full the battery is.
func Charge(m machine.Machine) *view.Meter {
	return &view.Meter{
		Label: "Battery charge", Level: share(m, "battery.charge"), Charge: true,
		Draining: m.Is("battery.state", "Discharging"),
	}
}

// charging is what the battery is doing and for how long, and that in fewer words.
func charging(m machine.Machine) []string {
	state, _ := m.Text("battery.state")
	switch state {
	case "Discharging":
		state = "On battery"
	case "Waiting to charge", "Waiting to discharge": // as with a limit on charging
		state = "Not charging"
	case "", "Unknown":
		state = "Charge"
	}
	time := ""
	if m.State("battery.time_left") == metric.OK {
		time = known(m, "battery.time_left")
	}
	switch {
	case state == "On battery" && time != "":
		return []string{time + " left", state}
	case state == "Charging" && time != "":
		return []string{"Full in " + time, state}
	}
	return []string{state}
}

// homeDisk is the disk with the home folders, which mostly is that of the system.
func homeDisk(m machine.Machine) metric.Row {
	var found metric.Row
	for _, disk := range m.Rows("disks.mounted") {
		path := disk.Text("path")
		if disk.Number("size") > 0 && (path == "/home" || path == "/" && found == nil) {
			found = disk
		}
	}
	return found
}

func room(disk metric.Row) Vital {
	size := disk.Number("size")
	return Vital{
		Label: "Disk space", Value: Said{Says: words.Storage(disk.Number("free"))},
		Captions: []string{"Free of " + words.Whole(words.Storage(size))},
		Meter:    &view.Meter{Label: "Disk space in use", Level: disk.Number("used") / size},
		Leads:    &view.Place{Page: "disks"},
	}
}
