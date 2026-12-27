package metrics

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestARuleIsKeptOnlyWhileItIsNeeded(t *testing.T) {
	text := withRule("", "a.speed", "auto", "high", `ATTR{speed}="high"`)
	text = withRule(text, "b.wake", "on", "off", `ATTR{wake}="off"`)
	// How it was at first is what counts, not how it was before this change.
	text = withRule(text, "a.speed", "high", "low", `ATTR{speed}="low"`)
	want := removable + "\n# atmos:b.wake without Atmos: on\nATTR{wake}=\"off\"\n# atmos:a.speed without Atmos: auto\nATTR{speed}=\"low\"\n"
	if text != want {
		t.Fatalf("got\n%s", text)
	}
	text = withRule(withRule(text, "a.speed", "low", "auto", "x"), "b.wake", "off", "on", "x")
	if text != removable+"\n" {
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
