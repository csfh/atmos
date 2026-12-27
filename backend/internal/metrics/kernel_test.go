package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestOneKernelLineChanges(t *testing.T) {
	had := "# Written by Atmos.\nvm.swappiness = 10\nvm.dirty_ratio = 5\n"
	want := "# Written by Atmos.\nvm.swappiness = 20\nvm.dirty_ratio = 5\n"
	if got := withKernelLine(had, "vm.swappiness", "20"); got != want {
		t.Errorf("got %q", got)
	}
	if got := withKernelLine(had, "vm.dirty_ratio", ""); got != "# Written by Atmos.\nvm.swappiness = 10\n" {
		t.Errorf("without it: %q", got)
	}
}

// Of two files with the same setting the one that is later in the alphabet counts at the next start.
func TestKernelFileIsReadLast(t *testing.T) {
	for _, other := range []string{"99-omarchy-sysctl.conf", "99-omarchy-desktop.conf", "99-sysctl.conf", "my-own.conf"} {
		if filepath.Base(kernelFile) < other {
			t.Errorf("%s has the last word over %s", other, kernelFile)
		}
	}
}

// What the file had under its first name goes with it.
func TestKernelFileMoves(t *testing.T) {
	root := t.TempDir()
	early := filepath.Join(root, kernelEarly)
	if err := os.MkdirAll(filepath.Dir(early), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(early, []byte("# Written by Atmos.\nvm.swappiness = 10\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	if text, err := kernelText(h); err != nil || !strings.Contains(text, "vm.swappiness = 10") {
		t.Errorf("it begins with %q, %v", text, err)
	}
	if err := setKernel(h, "vm/vfs_cache_pressure", "50"); err != nil {
		t.Fatal(err)
	}
	did := strings.Join(h.Did(), "\n")
	if !strings.Contains(did, `rm -f "$2"`) || !strings.HasSuffix(did, " "+kernelFile+" "+kernelEarly+"\n  < # Written by Atmos.\n  < vm.swappiness = 10\n  < vm.vfs_cache_pressure = 50") {
		t.Errorf("the early one stays: %s", did)
	}
}
