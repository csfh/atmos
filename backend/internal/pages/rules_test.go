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
