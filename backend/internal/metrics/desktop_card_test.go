package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// twoCards is a machine with a card in a dock and one of its own, that the user has udev names for.
func twoCards(t *testing.T) string {
	root := t.TempDir()
	for node, c := range map[string][3]string{
		"card1": {"0000:64:00.0", "0x1002", "0x73bf"}, "card2": {"0000:c3:00.0", "0x1002", "0x1586"},
	} {
		device := "/sys/devices/pci0000:00/" + c[0]
		writeAt(t, root, device+"/vendor", c[1]+"\n")
		writeAt(t, root, device+"/device", c[2]+"\n")
		linkAt(t, root, "/sys/class/drm/"+node+"/device", "../../../devices/pci0000:00/"+c[0])
		writeAt(t, root, "/dev/dri/"+node, "")
	}
	writeAt(t, root, "/commands/lspci -Dnnk -d ::03xx",
		"0000:64:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Navi 21 [Radeon RX 6900 XT] [1002:73bf] (rev c0)\n\tKernel driver in use: amdgpu\n"+
			"0000:c3:00.0 Display controller [0380]: Advanced Micro Devices, Inc. [AMD/ATI] Strix Halo [Radeon Graphics] [1002:1586] (rev c1)\n\tKernel driver in use: amdgpu\n")
	return root
}

func TestTheCardThatDrawsTheDesktop(t *testing.T) {
	root := twoCards(t)
	h := hostOf(root)
	want := func(now string, offered int) {
		t.Helper()
		if got, err := desktopCard(h.Fresh()); got != now || err != nil {
			t.Errorf("it is %q, %v, and not %q", got, err, now)
		}
		if all, err := desktopCards(h.Fresh()); len(all) != offered || err != nil {
			t.Errorf("offered: %v, %v", all, err)
		}
	}
	want(automatic, 3)
	// Without a name that stays the same, one is made for each.
	if err := setDesktopCard(h, "0000:c3:00.0"); err != nil {
		t.Fatal(err)
	}
	text, _ := os.ReadFile(filepath.Join(root, "home/user", desktopFile))
	if !strings.Contains(string(text), "export AQ_DRM_DEVICES=/dev/dri/atmos-0000-c3-00-0:/dev/dri/atmos-0000-64-00-0\n") {
		t.Errorf("%s", text)
	}
	did := strings.Join(h.Did(), "\n")
	for _, slot := range []string{"0000:c3:00.0", "0000:64:00.0"} {
		if !strings.Contains(did, `KERNELS=="`+slot+`", SYMLINK+="dri/atmos-`+strings.NewReplacer(":", "-", ".", "-").Replace(slot)+`"`) {
			t.Errorf("no rule names %s:\n%s", slot, did)
		}
	}
	linkAt(t, root, "/dev/dri/atmos-0000-c3-00-0", "card2")
	linkAt(t, root, "/dev/dri/atmos-0000-64-00-0", "card1")
	want("0000:c3:00.0", 3)
	if err := setDesktopCard(h.Fresh(), automatic); err != nil {
		t.Fatal(err)
	}
	want(automatic, 3)
	// A file of the user's says which. Atmos goes over it, and leaves it alone.
	writeAt(t, root, "/home/user/.config/uwsm/env.d/50-mine.conf", "export AQ_DRM_DEVICES=\"/dev/dri/atmos-0000-64-00-0:/dev/dri/card2\"\n")
	want("0000:64:00.0", 2)
	if err := setDesktopCard(h.Fresh(), "0000:c3:00.0"); err != nil {
		t.Fatal(err)
	}
	want("0000:c3:00.0", 3)
	if setDesktopCard(h.Fresh(), "0000:99:00.0") == nil {
		t.Error("a card that isn't there was chosen")
	}
}
