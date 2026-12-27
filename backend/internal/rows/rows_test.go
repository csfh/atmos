package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/view"
)

// lists are all of them, by the key that they have on their page.
var lists = map[string]func(machine.Machine) []view.Entry{
	"list audio.cards":             SoundCards,
	"list audio.programs":          Sounding,
	"list camera.controls":         Webcams,
	"list displays.controls":       DisplayControls,
	"list film.displays":           FilmDisplays,
	"list graphics.controls":       GraphicsControls,
	"list hardware.thunderbolt":    Thunderbolt,
	"list hardware.usb":            Usb,
	"list network.controls":        Connections,
	"list agents.installed":        Agents,
	"list apps.installed":          Apps,
	"list apps.startup":            Startup,
	"list software.packages":       Packages,
	"list software.updates":        Updates,
	"list hooks.scripts":           Hooks,
	"list environment.variables":   Variables,
	"list system.channels":         Channels,
	"list accounts.groups":         Groups,
	"list services.system":         SystemServices,
	"list services.user":           UserServices,
	"list bar.widgets":             Widgets,
	"list dock.pinned":             Docked,
	"list displays.connected":      Displays,
	"list workspaces.layouts":      Layouts,
	"list workspaces.rules":        Workspaces,
	"list profiles.saved":          Profiles(func([]string) string { return "Changes Border in Windows" }),
	"list notifications.reminders": Reminders,
	"list diagnostics.hardware":    Checked,
	"list diagnostics.crashes":     Crashed,
	"list input.devices":           Devices,
	"list disks.drives":            Drives,
	"list disks.mounted":           Mounts,
	"list sensors.fans":            Fans,
	"list drivers.firmware":        Firmware,
	"list hardware.graphics":       Graphics,
	"list gpu.memory_used":         GraphicsMemory,
	"list network.interfaces":      Interfaces,
	"list hardware.memory":         Memory,
	"list bluetooth.nearby":        Nearby,
	"list bluetooth.devices":       Paired,
	"list network.listening":       Ports,
	"list system.processes":        Processes,
	"list input.compose":           Sequences,
	"list keys.shortcuts":          Shortcuts,
	"list sensors.temperature":     Temperatures,
	"list network.vpns":            Vpns,
	"list network.wifi_networks":   Wifi,
}

// Each list shows what testdata/rows.txt has of it for the made-up machine. `go test ./internal/rows -update` writes
// that anew, for the difference to be read.
func TestListsShowWhatTheyDid(t *testing.T) {
	shown := map[string]string{}
	for key, list := range lists {
		all := list(machinetest.MadeUp())
		Finish(all)
		shown[key] = machinetest.Describe(all)
	}
	machinetest.Same(t, "testdata/rows.txt", shown)
}
