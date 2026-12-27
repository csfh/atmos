package metrics

import "testing"

// The files of all folders are read by their names, and one in /etc stands in for one of its name elsewhere.
func TestADropInIsReadAsSystemdDoes(t *testing.T) {
	root := t.TempDir()
	h := hostOf(root)
	d := dropIn{file: "systemd/x.conf", section: "X", key: "Size"}
	step := func(path, text, want string) {
		t.Helper()
		writeAt(t, root, path, text)
		if got, err := d.read(h.Fresh()); got != want || err != nil {
			t.Errorf("after %s: %q, %v", path, got, err)
		}
	}
	step("/etc/systemd/x.conf", "[X]\n#Size=1\n", "")
	step("/etc/systemd/x.conf", "[X]\nSize=1\n", "1")
	step("/usr/lib/systemd/x.conf.d/50.conf", "[X]\nSize = 2\n", "2")
	step("/etc/systemd/x.conf.d/10.conf", "[X]\nSize=3\n", "2")
	step("/etc/systemd/x.conf.d/50.conf", "[X]\nOther=3\n", "3")
	step("/etc/systemd/x.conf.d/zz-atmos.conf", "[X]\nSize=9\n", "9")
	for _, bad := range []string{"1\nOther=2", "a b", "-x", "$(x)"} {
		if d.write(h, bad) == nil {
			t.Errorf("%q was written", bad)
		}
	}
}
