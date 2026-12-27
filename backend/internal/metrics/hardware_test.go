package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestSlotName(t *testing.T) {
	for name, want := range map[string]string{
		"P0 CHANNEL A DIMM 0": "Channel A, DIMM 0",
		"P1 CHANNEL A DIMM 0": "Processor 1, channel A, DIMM 0",
		"ChannelA-DIMM0":      "ChannelA-DIMM0",
	} {
		if got := slotName(name); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

func TestProcessorName(t *testing.T) {
	for told, want := range map[string]string{
		" AMD RYZEN AI MAX+ 395 w/ Radeon 8060S":          "AMD RYZEN AI MAX+ 395",
		"AMD Ryzen 7 7840U w/ Radeon  780M Graphics":      "AMD Ryzen 7 7840U",
		"AMD Ryzen 5 3500U with Radeon Vega Mobile Gfx":   "AMD Ryzen 5 3500U",
		"AMD Ryzen 9 5950X 16-Core Processor            ": "AMD Ryzen 9 5950X",
		"Intel(R) Core(TM) i7-10700K CPU @ 3.80GHz":       "Intel Core i7-10700K",
		"13th Gen Intel(R) Core(TM) i7-1360P":             "13th Gen Intel Core i7-1360P",
		"Intel(R) Core(TM) Ultra 7 155H":                  "Intel Core Ultra 7 155H",
		"Snapdragon X Elite":                              "Snapdragon X Elite",
		"QEMU Virtual CPU version 2.5+":                   "QEMU Virtual CPU version 2.5+",
		"Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz":       "Intel Xeon CPU E5-2680 v4",
		"AMD Athlon(tm) II X2 250 Processor":              "AMD Athlon II X2 250",
		"Intel(R) Processor 300":                          "Intel Processor 300",
		"Processor":                                       "Processor",
	} {
		if got := processorName(told); got != want {
			t.Errorf("%q is called %q, not %q", told, got, want)
		}
	}
}

func TestFirmwareDate(t *testing.T) {
	for date, want := range map[string]string{
		"07/08/2026": "2026-07-08",
		"12/31/09":   "2009-12-31",
		"2024-05-01": "2024-05-01",
		"31/12/2026": "31/12/2026",
		"May 2024":   "May 2024",
	} {
		if got := firmwareDate(date); got != want {
			t.Errorf("%s is written %s, not %s", date, got, want)
		}
	}
}

func TestHardwareForm(t *testing.T) {
	root := t.TempDir()
	dir := filepath.Join(root, "sys/class/dmi/id")
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	for number, want := range map[string]string{"9": "Laptop", "10": "Laptop", "31": "Laptop", "3": "Desktop", "35": "Mini PC", "13": "All-in-one", "2": "", "1": ""} {
		if err := os.WriteFile(filepath.Join(dir, "chassis_type"), []byte(number+"\n"), 0o644); err != nil {
			t.Fatal(err)
		}
		got, err := hardwareForm(metric.NewHost(root, time.Now()))
		if got != want || (err == nil) != (want != "") {
			t.Errorf("%s is %q, %v", number, got, err)
		}
	}
}
