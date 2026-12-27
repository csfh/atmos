package metrics

import (
	"cmp"
	"os"
	"path"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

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

// tellApart gives programs of one name the folder that each works in, if that isn't the same one: their numbers
// say nothing of which is which.
func tellApart(h *Host, all []*program) {
	alike := map[string][]*program{}
	for _, p := range all {
		if p.own { // the kernel doesn't tell it of others
			name := cmp.Or(p.app, p.name)
			alike[name] = append(alike[name], p)
		}
	}
	for _, those := range alike {
		if len(those) < 2 {
			continue
		}
		for _, p := range those {
			folder, _ := os.Readlink(h.Path("/proc/" + p.pid + "/cwd"))
			p.folder = strings.TrimSuffix(folder, " (deleted)")
			if rest, ok := strings.CutPrefix(p.folder+"/", h.Home("")+"/"); ok {
				p.folder = strings.TrimSuffix("~/"+rest, "/")
			}
		}
		if !slices.ContainsFunc(those, func(p *program) bool { return p.folder != those[0].folder }) {
			for _, p := range those {
				p.folder = ""
			}
		}
	}
}
