package metrics

import (
	"fmt"
	"maps"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// day keeps a day in fine steps and a month in coarse ones.
func day() Keep {
	return Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour)
}

func init() {
	Register(Timeseries{Name: "memory.usage", Unit: Percent, Every: polled, Keep: day(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "MemTotal", "MemAvailable")
		return 100 * used / max(total, 1), err
	})})
	Register(Timeseries{Name: "memory.used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, _, err := memory(h, "MemTotal", "MemAvailable")
		return used, err
	})})
	Register(Timeseries{Name: "memory.swap_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "SwapTotal", "SwapFree")
		if err == nil && total == 0 {
			err = Absent("no swap")
		}
		return used, err
	})})
	Register(Fact{Name: "memory.total", Read: func(h *Host) (string, error) {
		_, total, err := memory(h, "MemTotal", "MemAvailable")
		return size(total), err
	}})
	Register(Timeseries{Name: "system.load", Unit: Factor, Every: 5 * time.Second, Keep: day(), Read: One(func(h *Host) (float64, error) {
		return firstNumber(h, "/proc/loadavg")
	})})
	Register(Timeseries{Name: "cpu.frequency", Unit: Hertz, Every: polled, Keep: LatestOnly(), Read: One(cpuFrequency)})
	Register(Timeseries{Name: "disk.read", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(5))})
	Register(Timeseries{Name: "disk.written", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(9))})
	Register(Timeseries{Name: "sensors.temperature", Unit: Celsius, Every: polled, Keep: day(), Read: Each(sensors("temp", 1000))})
	Register(Timeseries{Name: "sensors.fans", Unit: RPM, Every: polled, Keep: day(), Read: Each(sensors("fan", 1))})
	Register(Timeseries{Name: "gpu.usage", Unit: Percent, Every: polled, Keep: day(), Read: Each(func(h *Host) (map[string]float64, error) {
		return eachCard(h, "gpu_busy_percent")
	})})
	Register(Timeseries{Name: "gpu.memory_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: Each(func(h *Host) (map[string]float64, error) {
		return eachCard(h, "mem_info_vram_used")
	})})
	Register(Timeseries{Name: "gpu.power", Unit: Watts, Every: polled, Keep: day(), Read: Each(gpuPower)})
	Register(Table{
		Name: "system.processes", On: Every(3 * time.Second), Key: "pid",
		Columns: []Column{
			TextColumn("pid"), TextColumn("name"), TextColumn("user"), NumberColumn("cpu", Percent), NumberColumn("memory", Bytes),
			FlagColumn("own"), NumberColumn("parts", Count), TextColumn("app"), TextColumn("icon"),
		},
		Read: processes,
	})
	for name, signal := range map[string]string{"system.end_process": "-TERM", "system.kill_process": "-KILL"} {
		Offer(Action{Name: name, Takes: []Column{TextColumn("pid")}, Run: func(h *Host, a Args) (string, error) {
			pid, err := strconv.Atoi(a.Text("pid"))
			if err != nil || pid < 2 { // 1 is the system itself, and less is a group
				return "", fmt.Errorf("there is no process %q", a.Text("pid"))
			}
			// Asked to close, a program sees to its other processes itself, and may ask about unsaved work
			// first. Stopped at once, it can't.
			if signal == "-TERM" {
				return "The program was asked to close.", h.Run("kill", signal, "--", strconv.Itoa(pid))
			}
			parts := partsOf(h, strconv.Itoa(pid))
			if err := h.Run("kill", signal, "--", strconv.Itoa(pid)); err != nil || len(parts) == 0 {
				return "", err
			}
			// Most end with the first, and that one is gone is no error.
			_ = h.Run("kill", append([]string{signal, "--"}, parts...)...)
			return "", nil
		}})
	}
	Register(Table{
		Name: "network.listening", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("protocol"), NumberColumn("port", Count), TextColumn("address"), TextColumn("program"), TextColumn("app"), FlagColumn("open")},
		Read:    listening,
	})
}

// memory reads two lines of /proc/meminfo and returns how much of the first is not in the second.
func memory(h *Host, all, free string) (used, total float64, err error) {
	text, err := h.File("/proc/meminfo")
	if err != nil {
		return 0, 0, err
	}
	found := map[string]float64{}
	for l := range strings.Lines(string(text)) {
		name, value, _ := strings.Cut(l, ":")
		if name == all || name == free {
			kilobytes, err := strconv.ParseFloat(strings.TrimSuffix(strings.TrimSpace(value), " kB"), 64)
			if err != nil {
				return 0, 0, fmt.Errorf("/proc/meminfo: %w", err)
			}
			found[name] = kilobytes * 1024
		}
	}
	if len(found) != 2 {
		return 0, 0, fmt.Errorf("/proc/meminfo has no %s and %s", all, free)
	}
	return found[all] - found[free], found[all], nil
}

func size(bytes float64) string {
	unit := 0
	for bytes >= 1024 && unit < 4 {
		bytes, unit = bytes/1024, unit+1
	}
	return strconv.FormatFloat(round(bytes, 1), 'f', -1, 64) + " " + [...]string{"B", "KB", "MB", "GB", "TB"}[unit]
}

// cpuFrequency is the average over the threads.
func cpuFrequency(h *Host) (float64, error) {
	names, err := h.List("/sys/devices/system/cpu/cpufreq")
	total, count := 0.0, 0.0
	for _, name := range names {
		if v, err := firstNumber(h, "/sys/devices/system/cpu/cpufreq/"+name+"/scaling_cur_freq"); err == nil {
			total, count = total+v*1000, count+1
		}
	}
	if err == nil && count == 0 {
		err = Absent("the processor doesn't report its speed")
	}
	return total / max(count, 1), err
}

// diskTraffic sums a column of /proc/diskstats, in sectors of 512 bytes, over whole real disks.
func diskTraffic(column int) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		text, err := h.File("/proc/diskstats")
		if err != nil {
			return nil, err
		}
		total := 0.0
		for l := range strings.Lines(string(text)) {
			f := strings.Fields(l)
			// A partition has no entry of its own here, and a virtual disk no device.
			if len(f) <= column || !h.Exists("/sys/block/"+f[2]+"/device") {
				continue
			}
			v, err := strconv.ParseFloat(f[column], 64)
			if err != nil {
				return nil, fmt.Errorf("/proc/diskstats: %w", err)
			}
			total += v * 512
		}
		return map[string]float64{"": total}, nil
	}
}

// chips are the sensors' own names, in words.
var chips = map[string]string{
	"k10temp": "Processor", "coretemp": "Processor", "amdgpu": "Graphics", "nouveau": "Graphics", "nvme": "Disk",
	"acpitz": "Mainboard", "cros_ec": "Mainboard", "thinkpad": "Mainboard", "spd5118": "Memory", "jc42": "Memory",
	"iwlwifi_1": "Wi-Fi",
}

var sensorLabels = map[string]string{
	"Tctl": "", "Tdie": "", "Composite": "", "edge": "", "junction": "hot spot", "mem": "memory", "Package id 0": "",
	"mainboard_power": "power stage", "mainboard_memory": "near memory", "mainboard_ambient": "air", "cpu": "near processor",
	"cpu_virtual": "processor estimate",
}

// chipName tells one disk or graphics card from another by its model, which stays the same when
// the kernel finds them in another order.
func chipName(h *Host, dir, chip string) string {
	switch title := chips[chip]; {
	case title == "Graphics":
		return cardName(h, dir+"/device", title)
	case title == "Disk":
		if model, err := trimmed(h, dir+"/device/model"); err == nil && model != "" {
			return model
		}
		return title
	case title != "":
		return title
	case strings.HasPrefix(chip, "mt79"):
		return "Wi-Fi"
	case strings.HasPrefix(chip, "r8169"), strings.HasPrefix(chip, "enp"):
		return "Network"
	}
	return chip
}

// sensors reads what the kernel's sensor chips measure, by "Chip label".
func sensors(kind string, scale float64) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		const root = "/sys/class/hwmon"
		found, err := h.List(root)
		if err != nil {
			return nil, err
		}
		out := map[string]float64{}
		// What the firmware has without a label is only for where nothing else knows the mainboard.
		unnamed := map[string]float64{}
		for _, hwmon := range found {
			dir := path.Join(root, hwmon)
			chip, err := trimmed(h, dir+"/name")
			if err != nil {
				continue
			}
			title, into := chipName(h, dir, chip), out
			if chip == "acpitz" {
				into = unnamed
			}
			files, _ := h.List(dir)
			alone := !slices.Contains(files, kind+"2_input")
			for _, file := range files {
				number, input := strings.CutSuffix(file, "_input")
				if !input || !strings.HasPrefix(number, kind) {
					continue
				}
				v, err := firstNumber(h, dir+"/"+file)
				if err != nil || kind == "temp" && (v <= 0 || v > 150000) { // nothing is connected there
					continue
				}
				name := title
				if label, err := trimmed(h, dir+"/"+number+"_label"); err == nil && label != "" {
					label, _, _ = strings.Cut(label, "@")
					if words, known := sensorLabels[label]; known {
						label = words
					}
					name += " " + label
				} else if number != kind+"1" || kind == "fan" && !alone {
					name += " " + strings.TrimPrefix(number, kind)
				}
				if name = strings.TrimSpace(name); has(into, name) {
					for n := 2; ; n++ {
						if again := fmt.Sprintf("%s (%d)", name, n); !has(into, again) {
							name = again
							break
						}
					}
				}
				into[name] = v / scale
			}
		}
		if !slices.ContainsFunc(slices.Collect(maps.Keys(out)), func(name string) bool { return strings.HasPrefix(name, "Mainboard") }) {
			maps.Copy(out, unnamed)
		}
		if len(out) == 0 {
			return nil, Absent(map[string]string{"temp": "no temperature sensor", "fan": "no fan that says how fast it turns"}[kind])
		}
		return out, nil
	}
}

func has(of map[string]float64, name string) bool {
	_, ok := of[name]
	return ok
}

type card struct{ dir, name string }

// cards lists the graphics cards, each with a name for people.
func cards(h *Host) ([]card, error) {
	names, err := h.List("/sys/class/drm")
	if err != nil {
		return nil, err
	}
	var out []card
	for _, name := range names {
		if number, ok := strings.CutPrefix(name, "card"); !ok || strings.ContainsFunc(number, func(r rune) bool { return r < '0' || r > '9' }) {
			continue
		}
		dir := "/sys/class/drm/" + name + "/device"
		out = append(out, card{dir: dir, name: cardName(h, dir, name)})
	}
	if len(out) == 0 {
		return nil, Absent("no graphics card")
	}
	return out, nil
}

// cardName finds a card in what lspci says, by its address.
func cardName(h *Host, dir, fallback string) string {
	device, err := filepath.EvalSymlinks(h.Path(dir))
	if err != nil {
		return fallback
	}
	for _, g := range graphics(h) {
		if g["address"] == filepath.Base(device) {
			return g["name"].(string)
		}
	}
	return fallback
}

func eachCard(h *Host, file string) (map[string]float64, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	out := map[string]float64{}
	for _, c := range all {
		if v, err := firstNumber(h, c.dir+"/"+file); err == nil {
			out[c.name] = v
		}
	}
	if len(out) == 0 {
		return nil, Absent("not reported by the graphics driver")
	}
	return out, nil
}

func gpuPower(h *Host) (map[string]float64, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	out := map[string]float64{}
	for _, c := range all {
		monitors, _ := h.List(c.dir + "/hwmon")
		for _, m := range monitors {
			for _, file := range []string{"power1_average", "power1_input"} {
				if v, err := firstNumber(h, c.dir+"/hwmon/"+m+"/"+file); err == nil {
					out[c.name] = v / 1e6
					break
				}
			}
		}
	}
	if len(out) == 0 {
		return nil, Absent("not reported by the graphics driver")
	}
	return out, nil
}

// A process is what the kernel tells of one: its name, the one that started it, and its job, which
// is a number that a shell gives to each command.
type process struct{ name, parent, job string }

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
	return process{name: name, parent: f[1], job: f[2]}, true
}

func cutLast(s, sep string) (before, after string, found bool) {
	if i := strings.LastIndex(s, sep); i >= 0 {
		return s[:i], s[i+len(sep):], true
	}
	return s, "", false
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

// firstOf is the process that a program began with, for one of its own: a browser has dozens. One
// belongs to the process that started it if it is of the same job and the same program. What a
// shell starts is a job of its own.
func firstOf(h *Host, all map[string]process, pid string) string {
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
			main := all[only[0]]
			all[pid] = process{name: main.name, parent: only[0], job: main.job}
		}
	}
}

// partsOf is the other processes of the program that began with this one.
func partsOf(h *Host, first string) []string {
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

// processes lists the 40 programs that use the processor most, and then by memory, with the 20 that
// use the most memory if they aren't among those.
func processes(h *Host) ([]Row, error) {
	// top's first round counts from when each process began, so the second is the one to use.
	out, err := h.Command("top", "-b", "-n", "2", "-d", "0.5", "-w", "512", "-e", "k", "-E", "k")
	if err != nil {
		return nil, err
	}
	account, _ := passwd(h)
	rounds := strings.Split(out, "\ntop - ")
	columns := map[string]int{}
	var rows []Row
	all, shared := map[string]process{}, map[string]float64{}
	for l := range strings.Lines(rounds[len(rounds)-1]) {
		f := strings.Fields(l)
		if len(f) > 0 && f[0] == "PID" {
			for i, name := range f {
				columns[name] = i
			}
			continue
		}
		if len(columns) == 0 || len(f) < len(columns) {
			continue
		}
		pid := f[columns["PID"]]
		_, err1 := strconv.Atoi(pid)
		cpu, err2 := strconv.ParseFloat(f[columns["%CPU"]], 64)
		resident, err3 := kilobytes(f[columns["RES"]])
		common, err4 := kilobytes(f[columns["SHR"]])
		if err1 != nil || err2 != nil || err3 != nil || err4 != nil {
			return nil, fmt.Errorf("top said %q", strings.TrimSpace(l))
		}
		shared[pid] = common * 1024
		if p, ok := processOf(h, pid); ok {
			all[pid] = p
		}
		rows = append(rows, Row{
			"pid": pid, "name": strings.Join(f[columns["COMMAND"]:], " "), "user": f[columns["USER"]], "cpu": cpu, "memory": resident * 1024, "parts": 1.0,
		})
	}
	if len(rows) == 0 {
		return nil, fmt.Errorf("top listed nothing")
	}
	underWine(h, all)
	rows = together(h, rows, all, shared)
	slices.SortStableFunc(rows, func(a, b Row) int {
		if d := b["cpu"].(float64) - a["cpu"].(float64); d != 0 {
			return sign(d)
		}
		return sign(b["memory"].(float64) - a["memory"].(float64))
	})
	rows = busiest(rows, 40, 20)
	looks := programLooks(h)
	for _, row := range rows {
		user := owner(h, row["pid"].(string), row["user"].(string))
		row["user"], row["own"] = user, len(account) > 0 && account[0] == user
		row["name"] = programName(h, row["pid"].(string), row["name"].(string))
		app := looks(row["name"].(string), fileName(h, row["pid"].(string)))
		row["app"], row["icon"] = app.name, app.icon
	}
	return rows, nil
}

// together makes one row of the processes of each program. What a process shares with others is most
// likely shared with the first, and counts once.
func together(h *Host, rows []Row, all map[string]process, shared map[string]float64) []Row {
	byPid := map[string]Row{}
	for _, row := range rows {
		byPid[row["pid"].(string)] = row
	}
	return slices.DeleteFunc(rows, func(row Row) bool {
		pid := row["pid"].(string)
		first := byPid[firstOf(h, all, pid)]
		if first == nil || first["pid"] == pid {
			return false
		}
		first["cpu"] = first["cpu"].(float64) + row["cpu"].(float64)
		first["memory"] = first["memory"].(float64) + max(0, row["memory"].(float64)-shared[pid])
		first["parts"] = first["parts"].(float64) + 1
		return true
	})
}

// busiest is the first rows of all, and of the others those that are among the heaviest, in the same
// order.
func busiest(all []Row, first, heaviest int) []Row {
	if len(all) <= first {
		return all
	}
	heavy := slices.Clone(all)
	slices.SortStableFunc(heavy, func(a, b Row) int { return sign(b["memory"].(float64) - a["memory"].(float64)) })
	least := heavy[min(heaviest, len(heavy))-1]["memory"].(float64)
	out := slices.Clone(all[:first])
	for _, row := range all[first:] {
		if row["memory"].(float64) >= least {
			out = append(out, row)
		}
	}
	return out
}

// programName is the whole name of a program. The kernel keeps no more than 15 bytes of it, so the
// rest comes from what was run: the program itself, or a script that its interpreter was given. A Windows
// program may be called there after what its first thread does, such as CrBrowserMain.
func programName(h *Host, pid, name string) string {
	if file, _ := windowsProgram(h, pid); file != "" {
		return file[strings.LastIndexByte(file, '\\')+1:]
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

// owner is the whole name of the account that a process runs as. top cuts long ones, such as
// `systemd+`, and has only the number of an account that is known in a container alone.
func owner(h *Host, pid, user string) string {
	if _, err := strconv.Atoi(user); err == nil {
		return "account " + user
	}
	if !strings.HasSuffix(user, "+") {
		return user
	}
	status, err := h.File("/proc/" + pid + "/status")
	if err != nil {
		return user // It has ended.
	}
	for l := range strings.Lines(string(status)) {
		// Uid: real, effective, saved, file system. top shows the effective one.
		if f := strings.Fields(l); len(f) == 5 && f[0] == "Uid:" {
			if account, err := accountOf(h, f[2]); err == nil {
				return account[0]
			}
		}
	}
	return user
}

// kilobytes reads how top writes memory: large amounts get a letter.
func kilobytes(s string) (float64, error) {
	scale := 1.0
	if i := strings.IndexByte("mgt", s[len(s)-1]); i >= 0 {
		s, scale = s[:len(s)-1], [...]float64{1 << 10, 1 << 20, 1 << 30}[i]
	}
	v, err := strconv.ParseFloat(s, 64)
	return v * scale, err
}

func sign(v float64) int {
	switch {
	case v > 0:
		return 1
	case v < 0:
		return -1
	}
	return 0
}

// listening lists the ports that something waits on. Without being root, ss names only the user's
// own programs.
func listening(h *Host) ([]Row, error) {
	out, err := h.Command("ss", "-H", "-tulnp")
	if err != nil {
		return nil, err
	}
	seen := map[string]Row{}
	looks := programLooks(h)
	for l := range strings.Lines(out) {
		f := strings.Fields(l)
		if len(f) < 6 {
			continue
		}
		at := strings.LastIndex(f[4], ":")
		port, err := strconv.ParseFloat(f[4][at+1:], 64)
		if err != nil {
			continue
		}
		// [fe80::1]%eth0:546 names the interface behind the bracket.
		address, _, _ := strings.Cut(f[4][:at], "%")
		address = strings.Trim(address, "[]")
		program, app := "", ""
		if len(f) > 6 {
			if parts := strings.SplitN(f[6], `"`, 3); len(parts) == 3 {
				program = parts[1]
				if _, rest, ok := strings.Cut(parts[2], "pid="); ok {
					pid, _, _ := strings.Cut(rest, ",")
					program = programName(h, pid, program)
					app = looks(program, fileName(h, pid)).name
				}
			}
		}
		local := strings.HasPrefix(address, "127.") || address == "::1"
		where := map[string]string{"0.0.0.0": "Everywhere", "*": "Everywhere", "::": "Everywhere"}[address]
		if where == "" {
			where = address
		}
		if local {
			where = "This machine only"
		}
		id := f[0] + " " + f[4][at+1:] + " " + where
		if had := seen[id]; had == nil || had["program"] == "" {
			seen[id] = Row{"id": id, "protocol": strings.ToUpper(f[0]), "port": port, "address": where, "program": program, "app": app, "open": !local}
		}
	}
	var rows []Row
	for _, row := range seen {
		rows = append(rows, row)
	}
	slices.SortFunc(rows, func(a, b Row) int {
		if d := a["port"].(float64) - b["port"].(float64); d != 0 {
			return sign(d)
		}
		return strings.Compare(a["id"].(string), b["id"].(string))
	})
	return rows, nil
}
