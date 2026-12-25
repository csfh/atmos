package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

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
