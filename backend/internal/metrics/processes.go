package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"os"
	"path"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "system.processes", On: Every(3 * time.Second), Key: "pid",
		Columns: []Column{
			TextColumn("pid"), TextColumn("name"), TextColumn("user"), NumberColumn("cpu", Percent), NumberColumn("memory", Bytes),
			FlagColumn("own"), NumberColumn("parts", Count), TextColumn("app"), TextColumn("icon"),
			TextColumn("folder").Optional(), TextColumn("about").Optional(),
			// What a part of the desktop is for, and what else happens as it is ended.
			TextColumn("role").Optional(), TextColumn("ending").Optional(),
		},
		Read: new(workload).programs,
	})
	for name, signal := range map[string]string{"system.end_process": "-TERM", "system.kill_process": "-KILL"} {
		Offer(Action{Name: name, Takes: []Column{TextColumn("pid")}, Run: func(h *Host, a Args) (string, error) {
			pid, err := strconv.Atoi(a.Text("pid"))
			if err != nil || pid < 2 { // 1 is the system itself, and less is a group
				return "", fmt.Errorf("there is no process %q", a.Text("pid"))
			}
			if pid == os.Getpid() {
				return "", errors.New("Atmos needs this program to make changes. Use `atmos service stop` in a terminal")
			}
			// Asked to close, a program sees to its other processes itself, and may ask about unsaved work
			// first. Stopped at once, it can't.
			if signal == "-TERM" {
				return "The program was asked to close.", notEnded(h.Run("kill", signal, "--", strconv.Itoa(pid)))
			}
			parts := partsOf(h, strconv.Itoa(pid))
			if err := h.Run("kill", signal, "--", strconv.Itoa(pid)); err != nil || len(parts) == 0 {
				return "", notEnded(err)
			}
			// Most end with the first, and that one is gone is no error.
			_ = h.Run("kill", append([]string{signal, "--"}, parts...)...)
			return "", nil
		}})
	}
}

// notEnded says why a program was not ended, in plain words where kill has its own.
func notEnded(err error) error {
	switch {
	case err == nil:
		return nil
	case strings.Contains(err.Error(), "No such process"):
		return errors.New("this program has already ended")
	case strings.Contains(err.Error(), "Operation not permitted"):
		return errors.New("this program belongs to another user")
	}
	return err
}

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

// launcherIcon is the icon of the app that somebody opened to start this Windows program, or what Wine runs beside
// it, or "": all of these have other names than that. The desktop tells its programs, and Wine passes it on. Others
// get it from whatever started them as well, such as all that is run in a terminal, so only here it says what they are.
func launcherIcon(h *Host, pid string) string {
	if _, err := strconv.Atoi(pid); err != nil {
		return ""
	}
	if !strings.HasPrefix(fileName(h, pid), "wine") {
		return ""
	}
	// All of it can hold passwords: nothing but the one variable is looked at.
	environment, _ := h.File("/proc/" + pid + "/environ")
	for variable := range strings.SplitSeq(string(environment), "\x00") {
		file, ok := strings.CutPrefix(variable, "GIO_LAUNCHED_DESKTOP_FILE=")
		if !ok {
			continue
		}
		listed := func(folder appFolder) bool { return folder.path == path.Dir(file) }
		if !strings.HasSuffix(file, ".desktop") || !slices.ContainsFunc(appFolders(h), listed) {
			return ""
		}
		e, _ := readEntry(h, file)
		return e["Icon"]
	}
	return ""
}

// underWine puts the parts of Windows programs under the process that they belong to. Wine starts all of
// them alike, each as a job of its own. Where a program was opened twice, nothing tells whose they are.
func underWine(h *Host, all map[string]process) {
	type program struct{ file, parent string }
	first, parts := map[program][]string{}, map[string]program{}
	for pid, p := range all {
		if p.job == "0" {
			continue
		}
		file, part := windowsProgram(h, pid)
		of := program{file, p.parent}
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

// programName is the whole name of a program. The kernel keeps no more than 15 bytes of it, so the
// rest comes from what was run: the program itself, or a script that its interpreter was given. A Windows
// program may be called there after what its first thread does, such as CrBrowserMain, and so may what Node
// runs. One that started itself again through /proc/self/exe is called exe.
func programName(h *Host, pid, name string) string {
	if pid == kernelPid && name == kernelProcess {
		return "Linux kernel"
	}
	if file, _ := windowsProgram(h, pid); file != "" {
		return file[strings.LastIndexByte(file, '\\')+1:]
	}
	const first = "MainThread"
	if program, ok := strings.CutSuffix(name, "-"+first); ok && program != "" {
		return program
	}
	if name == "exe" || name == first {
		return cmp.Or(fileName(h, pid), name)
	}
	const kept = 15
	if len(name) != kept {
		return name
	}
	line, err := h.File("/proc/" + pid + "/cmdline")
	if err != nil {
		return name // It has ended.
	}
	for i, arg := range strings.Split(string(line), "\x00") {
		if i > 2 {
			break
		}
		// Some programs write their own line over it, with spaces between what it says.
		rest, ok := strings.CutPrefix(arg[strings.LastIndexByte(strings.SplitN(arg, " -", 2)[0], '/')+1:], name)
		if ok {
			rest, _, _ = strings.Cut(rest, " ")
			return name + rest
		}
	}
	return name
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
