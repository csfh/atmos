package pages

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// shownOf is an item of a page as it is now.
func shownOf(t *testing.T, m machine.Machine, page, key string) view.Item {
	t.Helper()
	p, _ := Named(page)
	for _, section := range p.Show(m).Sections {
		for _, item := range section.Items {
			if item.Key == key {
				return item
			}
		}
	}
	t.Fatalf("%s shows no %s", page, key)
	return view.Item{}
}

func TestASettingSaysWhyItIsOfNoUse(t *testing.T) {
	m := machinetest.MadeUp()
	muted := machinetest.Value(m, "audio.muted", true)
	if slide := shownOf(t, muted, "sound", "audio.volume").Slide; !slide.Rests || slide.Why != "Muted." {
		t.Errorf("the volume is %+v", slide)
	}
	off := machinetest.Value(m, "network.wifi", false)
	if scan := shownOf(t, off, "network", "network.wifi_scan"); scan.Buttons[0].Waits == "" || scan.Hint != scan.Buttons[0].Waits {
		t.Errorf("scanning waits for nothing: %+v", scan)
	}
}

// Night light has a color temperature only while it is on. Just after it was switched on that is still being read.
func TestTheColorTemperatureWaitsForNightLight(t *testing.T) {
	m := machinetest.With(machinetest.MadeUp(), "displays.night_light_temperature",
		metric.Reading{State: metric.Unavailable, Reason: "night light is off"})
	shown := func(on bool) view.Item {
		return shownOf(t, machinetest.Value(m, "displays.night_light", on), "displays", "displays.night_light_temperature")
	}
	if off := shown(false); off.Value != "Off" || off.Hint != "Turn on Night light to change this." || off.Reading {
		t.Errorf("while it is off it is %+v", off)
	}
	if on := shown(true); !on.Reading || on.Absent {
		t.Errorf("just after it was switched on it is %+v", on)
	}
}

// With a battery there are two power profiles, and Omarchy changes from one to the other.
func TestOnlyALaptopHasTwoPowerProfiles(t *testing.T) {
	laptop := machinetest.MadeUp()
	desktop := machinetest.Without(laptop, "battery.charge", "battery")
	const two = "Remembered separately for battery and wall power."
	if hint := shownOf(t, laptop, "power", "power.profile").Hint; hint != two {
		t.Errorf("a laptop has %q", hint)
	}
	if hint := shownOf(t, desktop, "power", "power.profile").Hint; hint == two || hint == "" {
		t.Errorf("a desktop has %q", hint)
	}
}

// Several settings that a machine lacks for one reason have one line between them.
func TestWhatIsMissingIsSaidOnce(t *testing.T) {
	m := machinetest.MadeUp()
	m = machinetest.Without(m, "audio.microphone_volume", "microphone")
	m = machinetest.Without(m, "audio.microphone_muted", "microphone")
	line := shownOf(t, m, "sound", "missing audio.microphone_volume")
	if len(line.For) != 2 || line.Label != "Microphone volume, mute microphone: no microphone." {
		t.Errorf("it says %q for %v", line.Label, line.For)
	}
}

func TestAnOldReadingSaysSo(t *testing.T) {
	m := machinetest.With(machinetest.MadeUp(), "windows.border", metric.Reading{
		State: metric.Stale, Reason: "Hyprland doesn't answer", Values: metric.Values{"": 2.0},
	})
	item := shownOf(t, m, "windows", "windows.border")
	if item.Slide == nil || item.Hint != "Not updating: Hyprland doesn't answer." {
		t.Errorf("it says %q", item.Hint)
	}
}
