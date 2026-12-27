package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// needed are the readings that tell whether what an action needs is there.
var needed = map[string][]string{
	"network.wifi_scan":     {"network.wifi"},
	"network.wifi_join":     {"network.wifi"},
	"bluetooth.scan":        {"bluetooth.powered"},
	"bluetooth.pair":        {"bluetooth.powered"},
	"bluetooth.connect":     {"bluetooth.powered"},
	"audio.test":            {"audio.muted"},
	"audio.test_microphone": {"audio.microphone_muted", "audio.muted"},
}

// needs are what a button says of the things that it needs.
var needs = map[string]string{
	"Wi-Fi adapter":          "Needs a Wi-Fi adapter.",
	"NetworkManager":         "Needs NetworkManager to be running.",
	"Bluetooth adapter":      "Needs a Bluetooth adapter.",
	"the Bluetooth service":  "Needs the Bluetooth service to be running.",
	"microphone":             "Needs a microphone.",
	"speakers or headphones": "Needs speakers or headphones.",
}

// actionWaits is what to do first, for an action that can only fail as things are now, or nothing.
func actionWaits(m machine.Machine, action string) string {
	for _, name := range needed[action] {
		// It is there in all other cases, as far as anyone knows.
		if says := needs[m.Reading(name).Lacks]; says != "" {
			return says
		}
	}
	if first, ok := firsts[action]; ok {
		return first(m)
	}
	return ""
}

// firsts are what has to be set another way first, by the action.
var firsts = map[string]func(machine.Machine) string{
	"power.suspend":     func(m machine.Machine) string { return sleepless(m, "idle.suspend") },
	"power.hibernate":   func(m machine.Machine) string { return sleepless(m, "power.hibernation") },
	"network.wifi_scan": wifiOff,
	"network.wifi_join": wifiOff,
	"bluetooth.scan":    bluetoothOff,
	"bluetooth.pair":    bluetoothOff,
	"bluetooth.connect": bluetoothOff,
	"appearance.update_themes": func(m machine.Machine) string {
		return when(noneAdded(m, "appearance.themes"), "No themes were added.")
	},
	"appearance.update_icon_sets": func(m machine.Machine) string {
		return when(noneAdded(m, "appearance.icon_sets"), "No icon sets were added.")
	},
	"notifications.test": func(m machine.Machine) string {
		return when(m.On("notifications.do_not_disturb"), "Turn off Do Not Disturb first.")
	},
	"power.firmware": func(m machine.Machine) string {
		return when(m.State("power.firmware_settings") == metric.Unavailable, "Needs a machine with UEFI firmware.")
	},
	"audio.test": func(m machine.Machine) string {
		return first(
			when(m.On("audio.muted"), "Turn off Mute first."),
			when(m.Is("audio.volume", 0.0), "Turn up Volume first."))
	},
	"audio.test_microphone": func(m machine.Machine) string {
		return first(
			when(m.On("audio.microphone_muted"), "Turn off Mute microphone first."),
			when(m.Is("audio.microphone_volume", 0.0), "Turn up Microphone volume first."),
			// Not the switch right above it, which is off.
			when(m.On("audio.muted"), "Turn off Mute under Output first."),
			when(m.Is("audio.volume", 0.0), "Turn up Volume under Output first."))
	},
	// The desktop has one command for both, which would end it.
	"capture.record": func(m machine.Machine) string {
		return when(m.On("capture.recording"), "Stop the running recording first.")
	},
}

func wifiOff(m machine.Machine) string { return when(m.Off("network.wifi"), "Turn on Wi-Fi first.") }

func bluetoothOff(m machine.Machine) string {
	return when(m.Off("bluetooth.powered"), "Turn on Bluetooth first.")
}

// noneAdded is whether a table is known to have none that somebody added, and isn't only unread.
func noneAdded(m machine.Machine, table string) bool {
	for _, r := range m.Rows(table) {
		if r.Flag("own") {
			return false
		}
	}
	return m.Read(table)
}

// sleepless is why this machine can't suspend or hibernate, by what is said of the one or the other.
func sleepless(m machine.Machine, name string) string {
	now := m.Reading(name)
	switch {
	case now.State != metric.Unavailable:
		return ""
	case now.Mend != nil:
		return "Set up hibernation first."
	}
	return words.Sentence(first(now.Reason, "this machine can't sleep"))
}

// mended is the call that a reading says would help.
func mended(step *metric.Step) view.Call {
	key := []string{}
	for _, name := range []string{"name", "id"} {
		if on, ok := step.With[name].(string); ok {
			key = append(key, on)
		}
	}
	return view.Run(step.Name, view.Args(step.With), key...)
}

// starts is what starts the service that a setting is read from, if that is all it lacks.
func starts(step *metric.Step) *view.Button {
	if step == nil || step.Name != "services.start" {
		return nil
	}
	call := mended(step)
	return &view.Button{Label: "Start service", Does: &call}
}

// instead is what stands in place of the button of an action, and below its name, where the action first has to be set
// up.
func instead(m machine.Machine, action string) (*view.Button, string) {
	if action != "power.hibernate" {
		return nil, ""
	}
	mend := m.Reading("power.hibernation").Mend
	if mend == nil {
		return nil, ""
	}
	call := mended(mend)
	return &view.Button{Label: "Set up", Does: &call},
		"Needs as much disk space as there is memory. Opens in a terminal window."
}
