package metrics

import (
	"cmp"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{
		Name: "camera.connected", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			all := cameras(h)
			if len(all) == 0 {
				return "", Lacks("webcam")
			}
			names := make([]string, len(all))
			for i, c := range all {
				names[i] = c.title
			}
			return strings.Join(names, ", "), nil
		},
	})
}

// camera is a webcam. It mostly has several video devices, of which the first has its controls.
type camera struct{ id, title, file, plugged string }

func cameras(h *Host) []camera {
	var out []camera
	for _, name := range webcams(h) {
		title, _ := trimmed(h, videoDevices+name+"/name")
		number, _ := trimmed(h, videoDevices+name+"/dev")
		noted, _ := h.Text("/run/udev/data/c" + number)
		c := camera{id: name, title: cmp.Or(title, "Webcam"), file: "/dev/" + name}
		for l := range strings.Lines(noted) {
			if serial, ok := strings.CutPrefix(strings.TrimSpace(l), "E:ID_SERIAL="); ok {
				c.id = serial
			}
		}
		// It has another number each time that it is plugged in.
		if device, err := filepath.EvalSymlinks(h.Path(videoDevices + name + "/device")); err == nil {
			number, _ := os.ReadFile(filepath.Join(filepath.Dir(device), "devnum"))
			c.plugged = device + " " + strings.TrimSpace(string(number))
		}
		if !slices.ContainsFunc(out, func(had camera) bool { return had.id == c.id }) {
			out = append(out, c)
		}
	}
	return out
}
