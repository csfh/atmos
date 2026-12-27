package metrics

import (
	"fmt"
	"testing"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func TestTheSpeedOfADriveIsTheAverageItEndsWith(t *testing.T) {
	out := "disk WD_BLACK SN850X 1000GB\nread 512\nread 6903\nread 6871\nwrite 9.4\nwrite 5120\nwrite 4988\n"
	if said, err := driveSpeed(out); err != nil || said != "Reads 6871 MB/s, writes 4988 MB/s" {
		t.Errorf("%q, %v", said, err)
	}
	for _, out := range []string{"", "disk 990\n", "disk X\nread 100\n"} {
		if said, err := driveSpeed(out); err == nil {
			t.Errorf("%q: %q", out, said)
		}
	}
}

// A drive says what is on it. One with nothing in use says nothing, and what is on none is on none.
func TestDrivesHoldWhatIsMounted(t *testing.T) {
	disks := []Row{
		{"path": "/", "drive": "sda"}, {"path": "/boot", "drive": "sda"}, {"path": "/home", "drive": "sdb"},
		{"path": "/run/media/user/My stick", "drive": "sdb"}, {"path": "/mnt/server"},
	}
	for drive, want := range map[string]string{"sda": "[System Startup files]", "sdb": "[Home folders “My stick”]", "sdc": "[]"} {
		if got := heldBy(drive, disks); got == nil || fmt.Sprint(got) != want {
			t.Errorf("%s holds %v, not %s", drive, got, want)
		}
	}
}

// What starts the machine isn't called by its folder, and a stick has the name that somebody gave it.
func TestDisksAreCalledByWhatIsOnThem(t *testing.T) {
	for at, want := range map[string]string{
		"/": "System", "/home": "Home folders", "/boot": "Startup files", "/boot/efi": "Startup files", "/mnt/data": "data",
		"/run/media/user/My stick": "My stick",
	} {
		if title, _ := mountTitle(at); title != want {
			t.Errorf("%s is called %q, not %q", at, title, want)
		}
	}
}
