package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestTheSpaceThatHibernationTakes(t *testing.T) {
	root := machine(t, "before")
	write := func(file, text string) {
		file = filepath.Join(root, file)
		if err := errors.Join(os.MkdirAll(filepath.Dir(file), 0o755), os.WriteFile(file, []byte(text), 0o644)); err != nil {
			t.Fatal(err)
		}
	}
	says := func(want string) {
		t.Helper()
		if got, err := hibernationSpace(metric.NewHost(root, time.Now())); got != want || err != nil {
			t.Errorf("%q, %v instead of %q", got, err, want)
		}
	}
	const swaps = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n/dev/zram0                              partition\t8388604\t\t7418056\t\t100\n"
	write("proc/swaps", swaps+"/swap/swapfile                          file\t\t131157440\t6796244\t\t0\n")
	says("134 GB")
	// Memory that is packed takes nothing of the drive.
	write("proc/swaps", swaps)
	says("None")
	write("swap/swapfile", "")
	says("Not in use")
}

// The window tells these reasons apart by their words, in src/pages/rules.rs.
func TestWhyAMachineCannotHibernate(t *testing.T) {
	root := machine(t, "before")
	why := func() string {
		_, err := hibernation(metric.NewHost(root, time.Now()))
		if err == nil {
			return ""
		}
		return err.Error()
	}
	if said := why(); said != "" {
		t.Fatalf("it can, but: %s", said)
	}
	if err := os.Remove(filepath.Join(root, "commands/omarchy-hibernation-available")); err != nil {
		t.Fatal(err)
	}
	if said := why(); said != "hibernation is not set up" {
		t.Errorf("without swap: %q", said)
	}
	if err := os.WriteFile(filepath.Join(root, "sys/power/state"), []byte("freeze mem\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if said := why(); said != "the kernel doesn't allow hibernation" {
		t.Errorf("while the kernel is locked down: %q", said)
	}
	if err := os.WriteFile(filepath.Join(root, "sys/power/state"), []byte("\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if said := why(); said != "this machine can't sleep" {
		t.Errorf("without any sleep: %q", said)
	}
	file := filepath.Join(root, sleepOff)
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	if said := why(); said != "Omarchy has turned sleep off on this machine" {
		t.Errorf("turned off by Omarchy: %q", said)
	}
}

func TestChargeLimit(t *testing.T) {
	for there, want := range map[string]string{"true": "this machine can't limit charging", "false": "no battery"} {
		root := t.TempDir()
		for name, text := range map[string]string{
			"commands/omarchy-battery-limit status": "unsupported\n",
			"dbus/org.freedesktop.UPower.json": `{"/org/freedesktop/UPower/devices/DisplayDevice": {
				"org.freedesktop.UPower.Device": {"IsPresent": ` + there + `, "Percentage": 81}}}`,
		} {
			file := filepath.Join(root, name)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if _, err := metric.NewHost(root, time.Now()).Value("battery.charge_limit"); err == nil || err.Error() != want {
			t.Errorf("with a battery %s: %v", there, err)
		}
	}
}
