package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestProtection(t *testing.T) {
	const lsblk = "commands/lsblk -J -b -o NAME,PATH,TYPE,SIZE,MODEL,ROTA,TRAN,RM,HOTPLUG,MOUNTPOINTS"
	drives := func(text string) string { return `{"blockdevices": [{"type": "disk", "children": [` + text + `]}]}` }
	for _, c := range []struct{ name, file, text, want string }{
		{"security.secure_boot", secureBootFile, "\x06\x00\x00\x00\x01", "On"},
		{"security.secure_boot", secureBootFile, "\x16\x00\x00\x00\x00", "Off"},
		{"security.secure_boot", secureBootFile, "\x06", ""},
		{"security.secure_boot", "other", "", ""},
		{"security.drive_encryption", lsblk, drives(`{"type": "part", "mountpoints": ["/home", "/"]}`), "Off"},
		{"security.drive_encryption", lsblk, drives(`{"type": "part", "children": [{"type": "crypt", "mountpoints": ["/"]}]}`), "On"},
		// The volumes of LVM are within what is encrypted.
		{"security.drive_encryption", lsblk, drives(`{"type": "crypt", "children": [{"type": "lvm", "mountpoints": [null, "/"]}]}`), "On"},
		// Another one that is says nothing of the system's.
		{"security.drive_encryption", lsblk, drives(`{"type": "crypt", "mountpoints": ["/data"]}, {"type": "part", "mountpoints": ["/"]}`), "Off"},
		{"security.drive_encryption", lsblk, drives(`{"type": "part", "mountpoints": ["/data"]}`), ""},
	} {
		root := t.TempDir()
		file := filepath.Join(root, c.file)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(c.text), 0o644); err != nil {
			t.Fatal(err)
		}
		v, err := metric.NewHost(root, time.Now()).Value(c.name)
		if got, _ := v.(string); got != c.want || (err == nil) != (c.want != "") {
			t.Errorf("%s with %q: %q, %v", c.name, c.text, got, err)
		}
	}
}

func TestPasswordlessStart(t *testing.T) {
	for _, c := range []struct {
		state, want string
		image       bool
	}{
		{"", "Off", false}, {"", "Off", true}, {"MODE=always\nREMAINING=0\n", "Off", false},
		{"MODE=always\nREMAINING=0\n", "Always", true}, {"MODE=count\nREMAINING=1\n", "Next start", true},
		{"MODE=count\nREMAINING=3\nKEY_SLOT=1\n", "Next 3 starts", true}, {"MODE=count\nREMAINING=\n", "Off", true},
	} {
		root := t.TempDir()
		for file, text := range map[string]string{unlocksState: c.state, unlocksImage: "#"} {
			if file == unlocksState && c.state == "" || file == unlocksImage && !c.image {
				continue
			}
			file = filepath.Join(root, file)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if got, err := passwordlessStart(metric.NewHost(root, time.Now())); got != c.want || err != nil {
			t.Errorf("%q, %t: %q, %v", c.state, c.image, got, err)
		}
	}
}
