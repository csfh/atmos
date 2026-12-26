package metrics

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// writeAt writes a file of a made-up machine.
func writeAt(t *testing.T, root, path, text string) {
	t.Helper()
	at := filepath.Join(root, path)
	if err := os.MkdirAll(filepath.Dir(at), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(at, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
}

func linkAt(t *testing.T, root, path, to string) {
	t.Helper()
	at := filepath.Join(root, path)
	if err := os.MkdirAll(filepath.Dir(at), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(to, at); err != nil {
		t.Fatal(err)
	}
}

func hostOf(root string) *metric.Host {
	return metric.NewHost(root, time.Date(2026, 12, 22, 12, 0, 0, 0, time.UTC))
}

func TestARuleIsKeptOnlyWhileItIsNeeded(t *testing.T) {
	text := withRule("", "a.speed", "auto", "high", `ATTR{speed}="high"`)
	text = withRule(text, "b.wake", "on", "off", `ATTR{wake}="off"`)
	// How it was at first is what counts, not how it was before this change.
	text = withRule(text, "a.speed", "high", "low", `ATTR{speed}="low"`)
	want := rulesHeader + "\n# atmos:b.wake without Atmos: on\nATTR{wake}=\"off\"\n# atmos:a.speed without Atmos: auto\nATTR{speed}=\"low\"\n"
	if text != want {
		t.Fatalf("got\n%s", text)
	}
	text = withRule(withRule(text, "a.speed", "low", "auto", "x"), "b.wake", "off", "on", "x")
	if text != rulesHeader+"\n" {
		t.Errorf("set back, it has\n%s", text)
	}
}

// Whatever Atmos writes for udev has to be something that udev reads.
func TestUdevReadsTheRules(t *testing.T) {
	udevadm, err := exec.LookPath("udevadm")
	if err != nil {
		t.Skip("no udevadm")
	}
	root := machine(t, "before")
	h := hostOf(root)
	for _, c := range [][3]string{
		{"graphics.set", "0000:01:00.0 speed", "high"}, {"graphics.set", "0000:01:00.0 workload", "1"},
		{"graphics.set", "0000:01:00.0 power_limit", "120"}, {"graphics.set", "0000:01:00.0 automatic_fan", "off"},
		{"hardware.set_usb", "1532:00c3 wake", "off"}, {"hardware.set_usb", "0c45:6713 saving", "off"},
	} {
		if _, err := h.Act(c[0], map[string]any{"id": c[1], "to": c[2]}); err != nil {
			t.Fatal(c, err)
		}
	}
	if err := h.Change("power.light", "20"); err != nil {
		t.Fatal(err)
	}
	var rules []string
	for _, l := range h.Did() {
		if l, ok := strings.CutPrefix(l, "  < "); ok && !strings.HasPrefix(l, "#") {
			rules = append(rules, l)
		}
	}
	if len(rules) != 7 {
		t.Fatalf("%d rules: %q", len(rules), rules)
	}
	file := filepath.Join(t.TempDir(), "99-atmos.rules")
	if err := os.WriteFile(file, []byte(strings.Join(rules, "\n")+"\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if out, err := exec.Command(udevadm, "verify", "--resolve-names=never", file).CombinedOutput(); err != nil {
		t.Errorf("%s", out)
	}
}

// The files of all folders are read by their names, and one in /etc stands in for one of its name elsewhere.
func TestADropInIsReadAsSystemdDoes(t *testing.T) {
	root := t.TempDir()
	h := hostOf(root)
	d := dropIn{file: "systemd/x.conf", section: "X", key: "Size"}
	step := func(path, text, want string) {
		t.Helper()
		writeAt(t, root, path, text)
		if got, err := d.read(h.Fresh()); got != want || err != nil {
			t.Errorf("after %s: %q, %v", path, got, err)
		}
	}
	step("/etc/systemd/x.conf", "[X]\n#Size=1\n", "")
	step("/etc/systemd/x.conf", "[X]\nSize=1\n", "1")
	step("/usr/lib/systemd/x.conf.d/50.conf", "[X]\nSize = 2\n", "2")
	step("/etc/systemd/x.conf.d/10.conf", "[X]\nSize=3\n", "2")
	step("/etc/systemd/x.conf.d/50.conf", "[X]\nOther=3\n", "3")
	step("/etc/systemd/x.conf.d/zz-atmos.conf", "[X]\nSize=9\n", "9")
	for _, bad := range []string{"1\nOther=2", "a b", "-x", "$(x)"} {
		if d.write(h, bad) == nil {
			t.Errorf("%q was written", bad)
		}
	}
}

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

// Most webcams forget everything once they are unplugged.
func TestAWebcamIsToldAgain(t *testing.T) {
	root := machine(t, "before")
	h := hostOf(root)
	writeAt(t, root, "/home/user/"+lensFile, `{"0c45_Integrated_Camera_01": {"white_balance_temperature": "5000", "white_balance_automatic": "0", "zoom_absolute": "150"}, "gone": {"gain": "3"}}`)
	all := cameras(h)
	if len(all) != 1 {
		t.Fatal(all)
	}
	if err := tellCamera(h, all[0]); err != nil {
		t.Fatal(err)
	}
	want := []string{
		"v4l2-ctl -d /dev/video0 --set-ctrl zoom_absolute=150", "v4l2-ctl -d /dev/video0 --set-ctrl white_balance_automatic=0",
		"v4l2-ctl -d /dev/video0 --set-ctrl white_balance_temperature=5000",
	}
	if got := strings.Join(h.Did(), "\n"); got != strings.Join(want, "\n") {
		t.Errorf("it was told\n%s", got)
	}
}

func TestWhatADisplaySays(t *testing.T) {
	has := offered("(prot(monitor)type(LCD)model(PA32QCV)cmds(01 02 03)vcp(02 04 12 14(04 05 08 0E) 16 60(0F 11 15) 62 D6(01 05))mccs_ver(2.2)asset_eep(32))")
	if len(has) != 8 || strings.Join(has["60"], " ") != "0f 11 15" {
		t.Errorf("%v", has)
	}
	if offered("nothing") != nil {
		t.Error("codes of nothing")
	}
	now := answers("VCP 12 C 80 100\nVCP 14 CNC x00 x0f x00 x05\nVCP 60 SNC x11\nVCP 87 ERR\nVCP 62 CNC x01 x00 x00 xff\n")
	if now["12"] != (vcp{80, 100}) || now["14"].now != 5 || now["60"].now != 0x11 || now["62"] != (vcp{255, 256}) || len(now) != 4 {
		t.Errorf("%v", now)
	}
}

func TestTheSpeedOfTheCable(t *testing.T) {
	const both = "Settings for eth0:\n\tSupported link modes:   10baseT/Half\n\t                        2500baseT/Full\n\tLink partner advertised link modes:  1000baseT/Full\n\t                                     %s\n"
	for _, c := range [][3]string{
		{"2500", "2500baseT/Full", "2.5 Gb/s"},
		{"100", "2500baseT/Full", "100 Mb/s (up to 2.5 Gb/s, so check the cable)"},
		{"1000", "", "1 Gb/s (up to 2.5 Gb/s, but not at the other end)"},
	} {
		root := t.TempDir()
		writeAt(t, root, "/sys/class/net/eth0/operstate", "up\n")
		writeAt(t, root, "/sys/class/net/eth0/device/vendor", "x\n")
		writeAt(t, root, "/sys/class/net/eth0/speed", c[0]+"\n")
		writeAt(t, root, "/usr/bin/ethtool", "")
		writeAt(t, root, "/commands/ethtool eth0", strings.Replace(both, "%s", c[1], 1))
		if got, err := linkSpeed(hostOf(root)); got != c[2] || err != nil {
			t.Errorf("%q, %v", got, err)
		}
	}
}
