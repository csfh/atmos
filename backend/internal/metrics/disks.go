package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"path"
	"slices"
	"strconv"
	"strings"
	"syscall"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const udisks = Service("org.freedesktop.UDisks2")

func init() {
	Register(Table{
		Name: "disks.mounted", On: Every(10 * time.Second), Key: "path",
		Columns: []Column{
			TextColumn("path"), TextColumn("title"), TextColumn("device"), TextColumn("kind"), NumberColumn("size", Bytes), NumberColumn("used", Bytes),
			NumberColumn("free", Bytes), FlagColumn("full"), FlagColumn("explorable").Optional(), FlagColumn("encrypted").Optional(), TextColumn("drive").Optional(),
		},
		Read: mounts,
	})
	Register(Table{
		// As often as what is on them, so that a stick shows up in both lists at once.
		Name: "disks.drives", On: Every(10 * time.Second), Key: "device",
		Columns: []Column{
			TextColumn("device"), TextColumn("model"), NumberColumn("size", Bytes), TextColumn("kind"), FlagColumn("ejects").Optional(),
			// What it says of itself: why it is failing, and whether that is anything to worry about.
			TextColumn("health"), TextColumn("why").Optional(), FlagColumn("alert"),
			// What is on it, by the titles of disks.mounted, with quotes around what somebody else has named.
			ListColumn("holds"),
			NumberColumn("temperature", Celsius).Optional(), NumberColumn("worn", Percent).Optional(), NumberColumn("hours", Count).Optional(),
			NumberColumn("written", Bytes).Optional(),
		},
		Read: drives,
	})
	Offer(Action{Name: "disks.eject", Takes: []Column{TextColumn("device")}, Run: eject})
	Offer(Action{Name: "disks.show_usage", Takes: []Column{TextColumn("path").Optional()}, Run: showUsage})
	Offer(Action{Name: "disks.speed_test", Run: func(h *Host, _ Args) (string, error) {
		// Eight seconds of each, and what it takes to write the files first, which on a slow drive is a while.
		out, err := h.Do(Do{Name: "omarchy-disk-speedtest", Within: 3 * time.Minute})
		if err != nil {
			return "", err
		}
		return driveSpeed(out)
	}})
	Register(Choice{
		Name: "disks.log_size", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options("50M", "50 MB", "100M", "100 MB", "250M", "250 MB", "500M", "500 MB", "1G", "1 GB", "4G", "4 GB")
			now, err := logSize.read(h)
			if now == "" {
				return append(options(byDefault, "Automatic"), all...), err
			}
			return withOption(all, now, now+"B"), err
		},
		Read: func(h *Host) (string, error) {
			now, err := logSize.read(h)
			return cmp.Or(now, byDefault), err
		},
		Write: func(h *Host, to string) error {
			if to == byDefault {
				to = ""
			}
			return logSize.write(h, to)
		},
	})
}

// driveSpeed is what the speed test found, in megabytes a second. It prints a line for each second, and the
// average of all at the end of each part.
func driveSpeed(out string) (string, error) {
	last := map[string]float64{}
	for l := range strings.Lines(out) {
		what, rate, _ := strings.Cut(strings.TrimSpace(l), " ")
		if v, err := strconv.ParseFloat(rate, 64); err == nil {
			last[what] = v
		}
	}
	read, write := last["read"], last["write"]
	if read == 0 || write == 0 {
		return "", errors.New("the speed test returned no result")
	}
	return fmt.Sprintf("Reads %.0f MB/s, writes %.0f MB/s", read, write), nil
}

// fileSystems are those that df prints, by their device.
func fileSystems(out string) map[string]Row {
	by := map[string]Row{}
	for l := range strings.Lines(out) {
		f := strings.Fields(l)
		if len(f) < 6 || f[0] == "Filesystem" {
			continue
		}
		bytes, err1 := strconv.ParseFloat(f[2], 64)
		used, err2 := strconv.ParseFloat(f[3], 64)
		free, err3 := strconv.ParseFloat(f[4], 64)
		if err1 != nil || err2 != nil || err3 != nil || bytes == 0 {
			continue
		}
		at := strings.Join(f[5:], " ")
		if had := by[f[0]]; had == nil || len(at) < len(had.Text("path")) {
			title, _ := mountTitle(at)
			by[f[0]] = Row{"path": at, "title": title, "device": f[0], "kind": f[1], "size": bytes, "used": used, "free": free, "full": used > 0.95*bytes}
		}
	}
	return by
}

// mountTitle is what is kept where a file system is mounted, or the name of its folder, which for a stick is the stick's
// own. named is whether it is such a name.
func mountTitle(at string) (title string, named bool) {
	switch at {
	case "/":
		return "System", false
	case "/home":
		return "Home folders", false
	case "/boot", "/efi", "/boot/efi":
		return "Startup files", false
	}
	return path.Base(at), true
}

// mounts lists file systems once each, by the shortest path: btrfs mounts one many times.
func mounts(h *Host) ([]Row, error) {
	out, err := h.Command("df", "-B1", "--output=source,fstype,size,used,avail,target", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs", "-x", "overlay")
	if out == "" && err != nil { // it also complains about places it may not look
		return nil, err
	}
	var rows []Row
	has := h.Has(diskMap)
	drives, _ := blocks(h) // without it, or for one that isn't on a drive of this machine, nothing is said of either
	for _, row := range fileSystems(out) {
		for _, drive := range drives {
			if found, encrypted := holding([]block{drive}, row.Text("path")); found {
				row["encrypted"], row["drive"] = encrypted, drive.Name
				break
			}
		}
		// Not all can be looked into: that which starts the machine is mostly the administrator's.
		if has && syscall.Access(h.Path(row.Text("path")), readAndEnter) == nil {
			row["explorable"] = true
		}
		rows = append(rows, row)
	}
	sortRows(rows, "path")
	return rows, nil
}

// diskMap is the program of Omarchy that shows what takes up the space on a disk.
const diskMap = "disktree"

const readAndEnter = 4 | 1

// showUsage opens it for a disk, by where that is, or for the one with the home folder.
func showUsage(h *Host, a Args) (string, error) {
	if !h.Has(diskMap) {
		return "", Absent(diskMap + " is not installed")
	}
	at := a.Text("path")
	if at == "" {
		// Parts of one disk can be in several places, which it knows how to put together.
		return "", h.Launch(diskMap, "--disk")
	}
	all, err := mounts(h)
	if err != nil {
		return "", err
	}
	if !slices.ContainsFunc(all, func(r Row) bool { return r["path"] == at && r["explorable"] == true }) {
		return "", fmt.Errorf("%q is not a disk that can be looked at", at)
	}
	return "", h.Launch(diskMap, at)
}

// block is a drive, or what is on one.
type block struct {
	Name, Path, Type, Model, Tran string
	Size                          float64
	Rota, RM, Hotplug             bool
	Mountpoints                   []*string
	Children                      []block
}

func blocks(h *Host) ([]block, error) {
	var tree struct{ Blockdevices []block }
	err := askJSON(h, &tree, "lsblk", "-J", "-b", "-o", "NAME,PATH,TYPE,SIZE,MODEL,ROTA,TRAN,RM,HOTPLUG,MOUNTPOINTS")
	return tree.Blockdevices, err
}

// mounted is where a drive and all that is on it can be found.
func (b block) mounted() []string {
	var all []string
	for _, at := range b.Mountpoints {
		if at != nil && *at != "" {
			all = append(all, *at)
		}
	}
	for _, child := range b.Children {
		all = append(all, child.mounted()...)
	}
	return all
}

// ejects is whether it can be made ready to be taken out: it can be taken out at all, and is in use
// only because the desktop opened it as it was plugged in.
func (b block) ejects() bool {
	at := b.mounted()
	system := func(at string) bool { return !strings.HasPrefix(at, "/run/media/") }
	return (b.Tran == "usb" || b.RM || b.Hotplug) && len(at) > 0 && !slices.ContainsFunc(at, system)
}

// release closes everything on a drive, the innermost first.
func (b block) release(h *Host) error {
	for _, child := range b.Children {
		if err := child.release(h); err != nil {
			return err
		}
		if child.Type == "crypt" {
			if err := h.Run("udisksctl", "lock", "--no-user-interaction", "-b", b.Path); err != nil {
				return err
			}
		}
	}
	for _, at := range b.Mountpoints {
		if at == nil || *at == "" {
			continue
		}
		// Each time it takes away one of the places. What is still to be written is written first, which takes long on a
		// slow stick.
		_, err := h.Do(Do{Name: "udisksctl", Args: []string{"unmount", "--no-user-interaction", "-b", b.Path}, Within: 10 * time.Minute})
		if err != nil && strings.Contains(strings.ToLower(err.Error()), "busy") {
			return errors.New("the drive is in use. Close any files and programs that use it, then try again")
		}
		if err != nil {
			return err
		}
	}
	return nil
}

func eject(h *Host, a Args) (string, error) {
	all, err := blocks(h)
	if err != nil {
		return "", err
	}
	i := slices.IndexFunc(all, func(b block) bool { return b.Name == a.Text("device") && b.ejects() })
	if i < 0 {
		return "", fmt.Errorf("%q is not a drive that can be ejected", a.Text("device"))
	}
	if err := all[i].release(h); err != nil {
		return "", err
	}
	if all[i].Tran == "usb" {
		// Everything is written by now. This only stops it, which not all of them can do.
		_ = h.Run("udisksctl", "power-off", "--no-user-interaction", "-b", all[i].Path)
	}
	name := strings.TrimSpace(all[i].Model)
	if name == "" {
		name = "the drive"
	}
	return "You can now safely remove " + name + ".", nil
}

// drives lists whole disks with what they say about their own health, which UDisks may ask.
func drives(h *Host) ([]Row, error) {
	all, err := blocks(h)
	if err != nil {
		return nil, err
	}
	health := diskHealth(h)
	mounted, _ := h.Value("disks.mounted") // without it, nothing is said of what is on them
	disks, _ := mounted.([]Row)
	var rows []Row
	for _, d := range all {
		if d.Type != "disk" || d.Size == 0 || strings.HasPrefix(d.Name, "zram") || strings.HasPrefix(d.Name, "loop") {
			continue
		}
		kind := map[string]string{"nvme": "NVMe SSD", "usb": "USB"}[d.Tran]
		switch {
		case kind != "":
		case d.Rota:
			kind = "Hard disk"
		default:
			kind = "SSD"
		}
		row := Row{"device": d.Name, "model": strings.TrimSpace(d.Model), "size": d.Size, "kind": kind, "health": healthUnknown, "ejects": d.ejects(), "holds": heldBy(d.Name, disks)}
		maps.Copy(row, health[d.Name])
		row["alert"] = row["health"] == healthFailing || row["health"] == healthHot
		rows = append(rows, row)
	}
	sortRows(rows, "device")
	return rows, nil
}

// heldBy is what a drive has on it, for a sentence.
func heldBy(drive string, disks []Row) []string {
	holds := []string{}
	for _, m := range disks {
		if m["drive"] != drive {
			continue
		}
		title, named := mountTitle(m.Text("path"))
		if named {
			title = "“" + title + "”"
		}
		holds = append(holds, title)
	}
	return holds
}

// What a drive says of itself.
const (
	healthGood    = "Good"
	healthFailing = "Failing"
	healthHot     = "Too hot"
	healthUnknown = "Health unknown"
)

// nvmeHealth is what an NVMe drive warns of. Heat passes, and is no reason to replace it.
func nvmeHealth(warnings []any) (health, because string) {
	var why []string
	hot := false
	for _, w := range warnings {
		switch w {
		case "temperature":
			hot = true
		case "spare":
			why = append(why, "its spare space is used up")
		case "degraded":
			why = append(why, "it has had many errors")
		case "readonly":
			why = append(why, "nothing can be written to it")
		case "volatile_mem":
			why = append(why, "it may lose data when the power goes")
		default:
			why = append(why, strings.ReplaceAll(fmt.Sprint(w), "_", " "))
		}
	}
	switch {
	case len(why) > 0:
		return healthFailing, strings.Join(why, ", ")
	case hot:
		return healthHot, ""
	}
	return healthGood, ""
}

func nvmeRow(said map[string]any) Row {
	warnings, _ := said["SmartCriticalWarning"].([]any)
	health, why := nvmeHealth(warnings)
	row := Row{"health": health}
	say(row, "why", why)
	if v, ok := said["SmartPowerOnHours"].(float64); ok && v > 0 {
		row["hours"] = v
	}
	return withTemperature(row, said)
}

func ataRow(said map[string]any) Row {
	row := Row{"health": healthGood}
	if said["SmartFailing"] == true {
		row["health"] = healthFailing
	}
	if v, ok := said["SmartPowerOnSeconds"].(float64); ok && v > 0 {
		row["hours"] = math0(v / 3600)
	}
	return withTemperature(row, said)
}

// withTemperature adds how warm a drive is. UDisks says it in Kelvin, and 0 where it doesn't know.
func withTemperature(row Row, said map[string]any) Row {
	if v, ok := said["SmartTemperature"].(float64); ok && v > 0 {
		row["temperature"] = round(v-273.15, 1)
	}
	return row
}

// diskHealth is what the drives say of themselves, by their name in /dev.
func diskHealth(h *Host) map[string]Row {
	objects, err := h.ObjectsAt(udisks, "/org/freedesktop/UDisks2")
	if err != nil {
		return nil
	}
	out := map[string]Row{}
	for at, interfaces := range objects {
		block := interfaces["org.freedesktop.UDisks2.Block"]
		if block == nil {
			continue
		}
		drive, _ := block["Drive"].(string)
		about := objects[drive]
		row := Row{}
		if nvme := about["org.freedesktop.UDisks2.NVMe.Controller"]; nvme != nil {
			row = nvmeRow(nvme)
			if v, ok := lifetimeWritten(h, drive); ok {
				row["written"] = v
			}
		}
		if ata := about["org.freedesktop.UDisks2.Drive.Ata"]; ata != nil && ata["SmartSupported"] == true {
			row = ataRow(ata)
		}
		out[path.Base(at)] = row
	}
	return out
}

// lifetimeWritten is how much an NVMe drive has been given to write in its life. It says so only when asked, which is once
// an hour.
func lifetimeWritten(h *Host, drive string) (float64, bool) {
	out, err := h.CommandWhile(h.Now.Format("2006-01-02 15"), "busctl", "--json=short", "call", "org.freedesktop.UDisks2", drive,
		"org.freedesktop.UDisks2.NVMe.Controller", "SmartGetAttributes", "a{sv}", "0")
	if err != nil {
		return 0, false
	}
	var said struct {
		Data []struct {
			Total struct{ Data float64 } `json:"total_data_written"`
		}
	}
	if json.Unmarshal([]byte(out), &said) != nil || len(said.Data) == 0 || said.Data[0].Total.Data <= 0 {
		return 0, false
	}
	return said.Data[0].Total.Data, true
}

func math0(v float64) float64 { return round(v, 0) }
