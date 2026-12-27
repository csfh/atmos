package metrics

import (
	"fmt"
	"slices"
	"testing"
)

func TestWholeDevices(t *testing.T) {
	rows := wholeDevices(map[string][]string{
		"Mouse": {
			"drop-inc.-ctrl-v2-mouse", "drop-inc.-ctrl-v2-consumer-control-1", "razer-razer-viper-1", "razer-razer-viper-mouse",
			"razer-razer-viper-keyboard-1", "logitech-mx-master-3", "usb-optical-mouse", "some-touchpad", "ydotoold-virtual-device-1",
		},
		"Keyboard": {
			"power-button", "video-bus", "logitech-brio-consumer-control", "hl-virtual-keyboard-fcitx5", "ydotoold-virtual-device",
			"drop-inc.-ctrl-v2", "drop-inc.-ctrl-v2-keyboard", "drop-inc.-ctrl-v2-system-control", "drop-inc.-ctrl-v2-consumer-control",
			"razer-razer-viper", "razer-razer-viper-keyboard", "at-translated-set-2-keyboard", "",
		},
		"Tablet": {"wacom-one"},
	}, nil)
	var got []string
	for _, r := range rows {
		got = append(got, fmt.Sprint(r["kind"], ": ", r["name"]))
	}
	want := []string{
		"Keyboard: At Translated Set 2 Keyboard", "Keyboard: Drop Ctrl V2",
		"Mouse: Logitech Mx Master 3", "Mouse: Razer Viper", "Mouse: Usb Optical Mouse", "Tablet: Wacom One", "Touchpad: Some Touchpad",
	}
	if !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
}

func TestTouchpads(t *testing.T) {
	device := func(name, properties, keys string) string {
		return "N: Name=\"" + name + "\"\nB: PROP=" + properties + "\nB: KEY=" + keys + "\n\n"
	}
	got := touchpads(device("bcm5974", "5", "e520 10000 0 0 0 0") + // An Apple one.
		device("Some Mouse", "0", "ff0000 0 0 0 0") +
		device("Screen", "2", "e520 10000 0 0 0 0") +
		device("Everything", "0", "ffff ffff ffff ffff ffff ffff") +
		device("Buttons", "0", "4000"))
	if !slices.Equal(got, []string{"bcm5974"}) {
		t.Errorf("%q", got)
	}
	rows := wholeDevices(map[string][]string{"Mouse": {"bcm5974", "some-mouse"}}, got)
	if len(rows) != 2 || rows[1]["kind"] != "Touchpad" || rows[1]["id"] != "bcm5974" {
		t.Error(rows)
	}
}
