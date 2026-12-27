package metrics

import (
	"os"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// A process is what the kernel tells of one: its name, the one that started it, and its job, which
// is a number that a shell gives to each command. Then when it began, how long it has kept the processor
// busy, in hundredths of a second, and whether it has memory of its own, as those of the kernel don't.
type process struct {
	name, parent, job, began string
	busy                     float64
	resident                 bool
}

func processOf(h *Host, pid string) (process, bool) {
	stat, err := h.File("/proc/" + pid + "/stat")
	if err != nil {
		return process{}, false // It has ended.
	}
	// 77 (Web Content) S 1 77 …, and the name may have any character.
	before, after, ok := cutLast(string(stat), ")")
	_, name, _ := strings.Cut(before, "(")
	f := strings.Fields(after)
	if !ok || len(f) < 3 {
		return process{}, false
	}
	p := process{name: name, parent: f[1], job: f[2]}
	if len(f) > 21 {
		user, _ := strconv.ParseFloat(f[11], 64)
		system, _ := strconv.ParseFloat(f[12], 64)
		p.busy, p.began, p.resident = user+system, f[19], f[21] != "0"
	}
	return p, true
}

// allProcesses is every process by its number.
func allProcesses(h *Host) map[string]process {
	files, _ := h.List("/proc")
	all := map[string]process{}
	for _, name := range files {
		if _, err := strconv.Atoi(name); err != nil {
			continue
		}
		if p, ok := processOf(h, name); ok {
			all[name] = p
		}
	}
	return all
}

// memoryOf is what a process has in memory, and how much of that it shares with others.
func memoryOf(h *Host, pid string) (resident, shared float64) {
	text, err := h.File("/proc/" + pid + "/statm")
	f := strings.Fields(string(text))
	if err != nil || len(f) < 3 {
		return 0, 0 // It has ended.
	}
	page := float64(os.Getpagesize())
	resident, _ = strconv.ParseFloat(f[1], 64)
	shared, _ = strconv.ParseFloat(f[2], 64)
	return resident * page, shared * page
}

// runs is the file of the program that a process runs, or "" for one that isn't the user's own.
func runs(h *Host, pid string) string {
	file, _ := os.Readlink(h.Path("/proc/" + pid + "/exe"))
	return file
}

// fileName is what the file is called that a process runs. The process may call itself something
// else, and the file may be gone since an update.
func fileName(h *Host, pid string) string {
	file := strings.TrimSuffix(runs(h, pid), " (deleted)")
	return file[strings.LastIndexByte(file, '/')+1:]
}

// What the kernel itself does begins with this process. In a container it isn't there, and the number is
// that of any other.
const kernelPid, kernelProcess = "2", "kthreadd"

// firstOf is the process that a program began with, for one of its own: a browser has dozens. One
// belongs to the process that started it if it is of the same job and the same program. What a
// shell starts is a job of its own. The kernel has hundreds, one for each thing that it does.
func firstOf(h *Host, all map[string]process, pid string) string {
	if all[pid].parent == kernelPid && all[kernelPid].name == kernelProcess {
		return kernelPid
	}
	for range len(all) {
		p := all[pid]
		parent, known := all[p.parent]
		if !known || p.job == "0" || p.job != parent.job {
			break
		}
		if p.name != parent.name {
			if file := runs(h, pid); file == "" || file != runs(h, p.parent) {
				break
			}
		}
		pid = p.parent
	}
	return pid
}

// partsOf is the other processes of the program that began with this one.
func partsOf(h *Host, first string) []string {
	all := allProcesses(h)
	underWine(h, all)
	// One may be asked for that is itself a part, and then what is above it is not meant.
	top := all[first]
	top.parent = ""
	all[first] = top
	var parts []string
	for pid := range all {
		if pid != first && firstOf(h, all, pid) == first {
			parts = append(parts, pid)
		}
	}
	slices.Sort(parts)
	return parts
}

// owner is the name of the account that a process runs as. One that is known in a container alone has
// only a number.
func owner(h *Host, pid string) string {
	status, err := h.File("/proc/" + pid + "/status")
	if err != nil {
		return "" // It has ended.
	}
	for l := range strings.Lines(string(status)) {
		// Uid: real, effective, saved, file system. What it may do is up to the effective one.
		if f := strings.Fields(l); len(f) == 5 && f[0] == "Uid:" {
			if account, err := accountOf(h, f[2]); err == nil {
				return account[0]
			}
			return "account " + f[2]
		}
	}
	return ""
}
