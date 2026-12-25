package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The version is that of the makers, and of no other package whose name begins or ends alike.
func TestPackageVersion(t *testing.T) {
	root := t.TempDir()
	for _, folder := range []string{"lib32-mesa-1:25.0.0-1", "mesa-1:26.3.1-3", "mesa-utils-9.0.0-7", "7zip-24.09-2", "gtk4-1:4.20.2-1.1"} {
		if err := os.MkdirAll(filepath.Join(root, packageFolder, folder), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for name, want := range map[string]string{
		"mesa": "26.3.1", "lib32-mesa": "25.0.0", "mesa-utils": "9.0.0", "7zip": "24.09", "gtk4": "4.20.2", "gtk": "", "vulkan": "",
	} {
		if got := packageVersion(h, name); got != want {
			t.Errorf("%s: got %q, want %q", name, got, want)
		}
	}
	if got := packageVersion(metric.NewHost(t.TempDir(), time.Now()), "mesa"); got != "" {
		t.Errorf("without a package folder: %q", got)
	}
}
