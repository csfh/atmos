package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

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
