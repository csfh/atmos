package metrics

import (
	"cmp"
	"os"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{Name: "capture.webcam_use", On: Every(polled), Keep: NoHistory, Read: usesWebcam})
}

const videoDevices = "/sys/class/video4linux/"

// webcams asks what udev noted of each video device, as opening one can switch its light on. A webcam mostly has
// several, and only some have a picture.
func webcams(h *Host) []string {
	all, _ := h.List(videoDevices)
	return slices.DeleteFunc(slices.Clone(all), func(name string) bool {
		number, _ := h.Text(videoDevices + name + "/dev")
		noted, _ := h.Text("/run/udev/data/c" + strings.TrimSpace(number))
		return !strings.Contains(noted, ":capture:")
	})
}

// timesOpen says whether one of these is open, and whether all of them would say so. A driver counts how often its
// devices are. Mostly that is never, and no program has to be looked at.
func timesOpen(h *Host, devices []string) (open, counted bool) {
	counted = true
	for _, name := range devices {
		times, _ := h.Text(videoDevices + name + "/device/driver/module/refcnt")
		times = strings.TrimSpace(times)
		counted = counted && times != ""
		open = open || times != "0" && times != ""
	}
	return open, counted
}

// usesWebcam names the programs that have a webcam open.
func usesWebcam(h *Host) (string, error) {
	devices := webcams(h)
	if len(devices) == 0 {
		return "", Absent("no webcam")
	}
	open, counted := timesOpen(h, devices)
	if counted && !open {
		return "None", nil
	}
	var names []string
	var looks func(names ...string) look
	files, _ := h.List("/proc")
	for _, pid := range files {
		if _, err := strconv.Atoi(pid); err != nil || !opened(h, pid, devices) {
			continue
		}
		p, ok := processOf(h, pid)
		if !ok {
			continue // It has ended.
		}
		if looks == nil {
			looks = programLooks(h)
		}
		name := programName(h, pid, p.name)
		name = cmp.Or(looks(name, fileName(h, pid)).name, name)
		if name == "pipewire" {
			// It opens the webcam for programs that ask the desktop for it.
			name = "A program that uses PipeWire"
		}
		names = append(names, name)
	}
	if len(names) == 0 && open {
		// What another account has open is for the administrator to look at.
		return "Unknown program", nil
	}
	slices.Sort(names)
	return cmp.Or(strings.Join(slices.Compact(names), ", "), "None"), nil
}

// opened is whether a process has one of these devices open.
func opened(h *Host, pid string, devices []string) bool {
	folder := h.Path("/proc/" + pid + "/fd")
	files, _ := os.ReadDir(folder) // Those of others can't be read.
	return slices.ContainsFunc(files, func(file os.DirEntry) bool {
		to, _ := os.Readlink(folder + "/" + file.Name())
		name, ok := strings.CutPrefix(to, "/dev/")
		return ok && slices.Contains(devices, name)
	})
}
