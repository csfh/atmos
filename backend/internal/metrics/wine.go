package metrics

import (
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// windowsProgram is the file of a Windows program that a process runs with Wine, such as
// `C:\Games\Game.exe`, or "" for any other. A part is one that Chromium started to help the first, and is
// told what for.
func windowsProgram(h *Host, pid string) (file string, part bool) {
	if !strings.HasPrefix(fileName(h, pid), "wine") {
		return "", false
	}
	line, err := h.File("/proc/" + pid + "/cmdline")
	if err != nil {
		return "", false // It has ended.
	}
	args := strings.Split(string(line), "\x00")
	if len(args[0]) < 3 || args[0][1:3] != `:\` {
		return "", false
	}
	return args[0], slices.ContainsFunc(args, func(arg string) bool { return strings.HasPrefix(arg, "--type=") })
}

// underWine puts the parts of Windows programs under the process that they belong to. Wine starts all of
// them alike, each as a job of its own. Where a program was opened twice, nothing tells whose they are.
func underWine(h *Host, all map[string]process) {
	type opened struct{ file, parent string }
	first, parts := map[opened][]string{}, map[string]opened{}
	for pid, p := range all {
		if p.job == "0" {
			continue
		}
		file, part := windowsProgram(h, pid)
		of := opened{file, p.parent}
		switch {
		case file == "":
		case part:
			parts[pid] = of
		default:
			first[of] = append(first[of], pid)
		}
	}
	for pid, of := range parts {
		if only := first[of]; len(only) == 1 {
			main, p := all[only[0]], all[pid]
			p.name, p.parent, p.job = main.name, only[0], main.job
			all[pid] = p
		}
	}
}
