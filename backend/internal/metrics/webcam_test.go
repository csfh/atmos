package metrics

import (
	"os"
	"path/filepath"
	"strconv"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Only a program that has a device with a picture open uses the webcam. Where the driver says that nobody does, none
// is looked at.
func TestTheUseOfTheWebcam(t *testing.T) {
	const picture, sound = "/dev/video0", "/dev/snd/pcmC0D0c"
	for name, c := range map[string]struct {
		noted, times string
		open         map[string]string
		want, fails  string
	}{
		"nobody":             {":capture:", "0", nil, "None", ""},
		"the driver knows":   {":capture:", "0", map[string]string{"cheese": picture}, "None", ""},
		"two programs":       {":capture:", "2", map[string]string{"zoom": picture, "cheese": picture, "sh": sound}, "cheese, zoom", ""},
		"for another":        {":capture:", "1", map[string]string{"pipewire": picture}, "A program that uses PipeWire", ""},
		"of another account": {":capture:", "1", map[string]string{"sh": sound}, "Unknown program", ""},
		"a driver built in":  {":capture:", "", map[string]string{"cheese": picture}, "cheese", ""},
		"nothing with one":   {":", "0", nil, "", "no webcam"},
	} {
		root := t.TempDir()
		files := map[string]string{
			"sys/class/video4linux/video0/dev": "81:0\n",
			"run/udev/data/c81:0":              "E:ID_V4L_CAPABILITIES=" + c.noted + "\n",
		}
		if c.times != "" {
			files["sys/class/video4linux/video0/device/driver/module/refcnt"] = c.times + "\n"
		}
		pid := 100
		for program, at := range c.open {
			pid++
			of := filepath.Join("proc", strconv.Itoa(pid))
			files[of+"/stat"] = strconv.Itoa(pid) + " (" + program + ") S 1 1 1"
			if err := os.MkdirAll(filepath.Join(root, of, "fd"), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.Symlink(at, filepath.Join(root, of, "fd", "7")); err != nil {
				t.Fatal(err)
			}
		}
		for file, text := range files {
			file = filepath.Join(root, file)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		got, err := usesWebcam(metric.NewHost(root, time.Now()))
		why := ""
		if err != nil {
			why = err.Error()
		}
		if got != c.want || why != c.fails {
			t.Errorf("%s: %q, %q", name, got, why)
		}
	}
}
