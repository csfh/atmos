package metrics

import (
	"cmp"
	"errors"
	"maps"
	"os"
	"slices"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// program is a process, together with those of the same program that it started.
type program struct {
	pid, name string
	// cpu is a share of all that the processor can do in a second, and memory is in bytes. shared is how much of that
	// a process shares with others.
	cpu, memory, shared float64
	parts               int
	// user is whose it is, and own whether that is the user's.
	user string
	own  bool
	// app and icon are how people know it, and about and folder tell more of one that they don't, or of several alike.
	app, icon, about, folder string
}

func (p *program) row() Row {
	row := Row{
		"pid": p.pid, "name": p.name, "cpu": p.cpu, "memory": p.memory, "parts": float64(p.parts), "user": p.user, "own": p.own,
		"app": p.app, "icon": p.icon,
	}
	if p.about != "" {
		row["about"] = p.about
	}
	if p.folder != "" {
		row["folder"] = p.folder
	}
	return row
}

// A workload is how busy the processes of a machine were when they were last looked at, by its root. How
// much of the processor one uses is what it was busy since.
type workload struct {
	mu  sync.Mutex
	was map[string]workloadAt
	// about is what services say of themselves, by the file of each.
	about map[string]string
}

type workloadAt struct {
	at  time.Time
	all map[string]process
}

const (
	// A look that is older than this says nothing about now, as nobody has watched since.
	workloadKept = 10 * time.Second
	// The kernel counts in hundredths of a second, so there have to be some.
	workloadApart = 250 * time.Millisecond
)

// programs lists the 40 programs that use the processor most, and then by memory, with the 20 that
// use the most memory if they aren't among those.
func (w *workload) programs(h *Host) ([]Row, error) {
	w.mu.Lock()
	defer w.mu.Unlock()
	h, was, now := w.look(h)
	if len(now.all) == 0 {
		return nil, errors.New("/proc has no processes")
	}
	all := usage(h, was, now)
	underWine(h, now.all)
	all = together(h, all, now.all)
	slices.SortStableFunc(all, func(a, b *program) int {
		return cmp.Or(cmp.Compare(b.cpu, a.cpu), cmp.Compare(b.memory, a.memory))
	})
	all = busiest(all, 40, 20)
	w.describe(h, all)
	tellApart(h, all)
	rows := make([]Row, len(all))
	for i, p := range all {
		rows[i] = p.row()
	}
	return rows, nil
}

// look looks at all processes, and says how they were the last time. Without one that is recent it looks twice. The
// host is one that hasn't read anything before that.
func (w *workload) look(h *Host) (fresh *Host, was, now workloadAt) {
	look := func() workloadAt {
		at := h.Now
		if !h.Pretending() {
			at = time.Now()
		}
		return workloadAt{at, allProcesses(h)}
	}
	was, now = w.was[h.Path("/")], look()
	if now.at.Sub(was.at) > workloadKept {
		was = now
	}
	if early := workloadApart - now.at.Sub(was.at); early > 0 && !h.Pretending() {
		time.Sleep(early)
		h = h.Fresh()
		now = look()
	}
	if w.was == nil {
		w.was = map[string]workloadAt{}
	}
	w.was[h.Path("/")] = workloadAt{now.at, maps.Clone(now.all)}
	return h, was, now
}

// usage is what each process uses, by its number.
func usage(h *Host, was, now workloadAt) []*program {
	seconds := now.at.Sub(was.at).Seconds()
	var all []*program
	for pid, p := range now.all {
		one := &program{pid: pid, name: p.name, parts: 1}
		if seconds > 0 {
			busy := p.busy
			// The number may have been of another one, that has ended.
			if before := was.all[pid]; before.began == p.began {
				busy -= before.busy
			}
			one.cpu = max(0, busy/seconds)
		}
		if p.resident {
			one.memory, one.shared = memoryOf(h, pid)
		}
		all = append(all, one)
	}
	// Those that do nothing keep their places.
	slices.SortFunc(all, func(a, b *program) int {
		return cmp.Or(len(a.pid)-len(b.pid), strings.Compare(a.pid, b.pid))
	})
	return all
}

// together makes one of the processes of each program. What a process shares with others is most
// likely shared with the first, and counts once.
func together(h *Host, all []*program, processes map[string]process) []*program {
	byPid := map[string]*program{}
	for _, p := range all {
		byPid[p.pid] = p
	}
	return slices.DeleteFunc(all, func(p *program) bool {
		first := byPid[firstOf(h, processes, p.pid)]
		if first == nil || first == p {
			return false
		}
		first.cpu += p.cpu
		first.memory += max(0, p.memory-p.shared)
		first.parts++
		return true
	})
}

// busiest is the first of all, and of the others those that are among the heaviest, in the same
// order.
func busiest(all []*program, first, heaviest int) []*program {
	if len(all) <= first {
		return all
	}
	heavy := slices.Clone(all)
	slices.SortStableFunc(heavy, func(a, b *program) int { return cmp.Compare(b.memory, a.memory) })
	least := heavy[min(heaviest, len(heavy))-1].memory
	out := slices.Clone(all[:first])
	for _, p := range all[first:] {
		if p.memory >= least {
			out = append(out, p)
		}
	}
	return out
}

// describe says of each program whose it is, how people know it, and what it is there for if they don't.
func (w *workload) describe(h *Host, all []*program) {
	account, _ := passwd(h)
	looks := programLooks(h)
	var drawn *icons
	for _, p := range all {
		p.user, p.name = owner(h, p.pid), programName(h, p.pid, p.name)
		p.own = len(account) > 0 && account[0] == p.user
		app := looks(p.name, fileName(h, p.pid))
		if icon := launcherIcon(h, p.pid); app.icon == "" && icon != "" {
			if drawn == nil {
				drawn = newIcons(h)
			}
			app.icon = drawn.of(icon)
		}
		p.app, p.icon = app.name, app.icon
		if p.app != "" {
			continue
		}
		if p.about = w.serviceAbout(h, p.pid); p.about == "" {
			if script := scriptOf(h, p.pid, p.name); script != "" {
				p.about = "runs " + script
			}
		}
	}
}

// serviceAbout is what the service says of itself that a program runs in, or "" for one that runs in none. It is
// read once: hardly any changes while it runs.
func (w *workload) serviceAbout(h *Host, pid string) string {
	// 0::/user.slice/user-1000.slice/user@1000.service/app.slice/some.service
	group, err := h.File("/proc/" + pid + "/cgroup")
	at := strings.TrimSpace(string(group))
	unit := at[strings.LastIndex(at, "/")+1:]
	if err != nil || !unitName.MatchString(unit) {
		return ""
	}
	dirs := []string{"/etc/systemd/system/", "/run/systemd/system/", "/usr/lib/systemd/system/"}
	if strings.Contains(at, "/user@") {
		dirs = []string{h.Home(".config/systemd/user") + "/", "/etc/systemd/user/", "/run/systemd/user/", "/usr/lib/systemd/user/"}
	}
	key := h.Path(dirs[0] + unit)
	if about, known := w.about[key]; known {
		return about
	}
	// Several can be started from one file, such as getty@tty1.
	file := unit
	if name, _, ok := strings.Cut(unit, "@"); ok {
		file = name + "@.service"
	}
	about := ""
	for _, dir := range dirs {
		text, _ := h.Text(dir + file)
		if _, after, ok := strings.Cut("\n"+text, "\nDescription="); ok {
			about, _, _ = strings.Cut(after, "\n")
			break
		}
	}
	// What systemd is to fill in says little without that.
	if about = strings.TrimSpace(about); strings.Contains(about, "%") {
		about = ""
	}
	if w.about == nil {
		w.about = map[string]string{}
	}
	w.about[key] = about
	return about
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
