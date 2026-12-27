package metrics

import (
	"os"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAMalformedStatIsAnError(t *testing.T) {
	for _, stat := range []string{"", "intr 1\n", "cpu 1 2 3\n", "cpu 1 2 3 4 5 6 7 x\n"} {
		dir := t.TempDir()
		if err := os.MkdirAll(dir+"/proc", 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(dir+"/proc/stat", []byte(stat), 0o600); err != nil {
			t.Fatal(err)
		}
		if got, err := cpuTimes(metric.NewHost(dir, time.Now())); err == nil {
			t.Errorf("%q gave %v", stat, got)
		}
	}
}
