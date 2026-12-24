package metrics

import "testing"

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
