package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"path"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const udisks = Service("org.freedesktop.UDisks2")

func init() {
	Register(Table{
		Name: "disks.mounted", On: Every(10 * time.Second), Key: "path",
		Columns: []Column{TextColumn("path"), TextColumn("device"), TextColumn("kind"), NumberColumn("size", Bytes), NumberColumn("used", Bytes), NumberColumn("free", Bytes)},
		Read:    mounts,
	})
	Register(Table{
		// As often as what is on them, so that a stick shows up in both lists at once.
		Name: "disks.drives", On: Every(10 * time.Second), Key: "device",
		Columns: []Column{
			TextColumn("device"), TextColumn("model"), NumberColumn("size", Bytes), TextColumn("kind"), TextColumn("health"), FlagColumn("ejects").Optional(),
			NumberColumn("temperature", Celsius).Optional(), NumberColumn("worn", Percent).Optional(), NumberColumn("hours", Count).Optional(),
		},
		Read: drives,
	})
	Offer(Action{Name: "disks.eject", Takes: []Column{TextColumn("device")}, Run: eject})

	Register(Table{
		Name: "apps.installed", On: Every(10 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("comment"), TextColumn("source"), TextColumn("icon"), FlagColumn("at_login")},
		Read:    installedApps, Within: previewing + previewWithin,
	})
	Register(Table{
		Name: "apps.startup", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("command"), TextColumn("icon"), FlagColumn("on")},
		Read:    startupApps, Within: previewing + previewWithin,
	})
	Offer(Action{Name: "apps.open", Takes: []Column{TextColumn("id")}, Run: func(h *Host, a Args) (string, error) {
		if err := desktopID(a.Text("id")); err != nil {
			return "", err
		}
		return "", h.Launch("gtk-launch", a.Text("id"))
	}})
	Offer(Action{Name: "apps.set_startup", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Logs: func(h *Host, a Args) string {
		starting, _ := startupApps(h)
		all, _ := installedApps(h)
		return switched(called(append(starting, all...), "id", a.Text("id")), a)
	}, Run: setStartup})

	Register(Table{
		Name: "software.packages", On: Every(time.Minute), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("version"), TextColumn("about"), NumberColumn("size", Bytes), TextColumn("source")},
		Read:    packages, Within: 20 * time.Second, Follows: packageFolder,
	})
	// checkupdates downloads the package lists, so rarely, and when packages have changed.
	Register(Table{
		Name: "software.updates", On: Every(time.Hour), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("version"), TextColumn("available")},
		Read:    updates, Within: 45 * time.Second, Follows: packageFolder,
	})
	Offer(Action{Name: "software.add", Run: func(h *Host, _ Args) (string, error) {
		return "Choose what to add in the window that opens.", inTerminal(h, "omarchy-pkg-install")
	}})
	Offer(Action{Name: "software.remove", Takes: []Column{TextColumn("name")}, Run: func(h *Host, a Args) (string, error) {
		if !packageName.MatchString(a.Text("name")) {
			return "", fmt.Errorf("%q is not the name of a package", a.Text("name"))
		}
		return "Confirm it in the window that opens.", inTerminal(h, "sudo pacman -Rns "+a.Text("name"))
	}})

	Register(Table{
		Name: "hooks.scripts", On: Every(5 * time.Second), Key: "path",
		Columns: []Column{TextColumn("path"), TextColumn("name"), TextColumn("event"), FlagColumn("on")},
		Read:    hooks,
	})
	Offer(Action{Name: "hooks.set", Takes: []Column{TextColumn("path"), FlagColumn("on")}, Logs: func(_ *Host, a Args) string { return switched(a.Text("path"), a) }, Run: setHook})
	Offer(Action{Name: "hooks.edit", Takes: []Column{TextColumn("path")}, Run: func(h *Host, a Args) (string, error) {
		if _, err := findHook(h, a.Text("path")); err != nil {
			return "", err
		}
		return "", h.Launch("omarchy-launch-editor", h.Home(".config/omarchy/hooks/"+a.Text("path")))
	}})

	for name, user := range map[string]bool{"services.system": false, "services.user": true} {
		Register(Table{
			Name: name, On: Every(5 * time.Second), Key: "name",
			Columns: []Column{TextColumn("name"), TextColumn("about"), TextColumn("state"), FlagColumn("running"), FlagColumn("failed"), FlagColumn("at_start"), FlagColumn("can_enable")},
			Read:    func(h *Host) ([]Row, error) { return services(h, user) },
		})
	}
	for _, verb := range []string{"start", "stop", "restart", "enable", "disable"} {
		logs := func(_ *Host, a Args) string { return a.Text("name") }
		if verb == "restart" { // it runs as before
			logs = nil
		}
		Offer(Action{Name: "services." + verb, Takes: []Column{TextColumn("name"), FlagColumn("user")}, Logs: logs, Run: func(h *Host, a Args) (string, error) {
			if !unitName.MatchString(a.Text("name")) {
				return "", fmt.Errorf("%q is not the name of a service", a.Text("name"))
			}
			if a.Flag("user") {
				if a.Text("name") == "atmosd.service" && (verb == "stop" || verb == "restart") {
					return "", errors.New("this is what does it. Use `atmos service " + verb + "` in a terminal")
				}
				return "", unserved(verb, a.Text("name"), h.Run("systemctl", "--user", verb, a.Text("name")))
			}
			return "", unserved(verb, a.Text("name"), asking(h, "systemctl", verb, a.Text("name")))
		}})
	}

	// What a service said last is mostly why it failed.
	Offer(Action{Name: "services.log", Takes: []Column{TextColumn("name"), FlagColumn("user")}, Run: func(h *Host, a Args) (string, error) {
		if !unitName.MatchString(a.Text("name")) {
			return "", fmt.Errorf("%q is not the name of a service", a.Text("name"))
		}
		whose := "--system"
		if a.Flag("user") {
			whose = "--user"
		}
		// The shell would take the \x2d of a name apart. It can't have a quote.
		return "", inTerminal(h, "journalctl "+whose+" --pager-end --unit '"+a.Text("name")+"'")
	}})

	Register(Table{
		Name: "keys.shortcuts", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("keys"), TextColumn("does"), TextColumn("also")},
		Read:    shortcuts,
	})

	Register(Text{
		Name: "capture.screenshot_folder", On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return screenshotFolder(h) },
		Check: folder,
		Write: func(h *Host, dir string) error { return setEnvironment(h, "OMARCHY_SCREENSHOT_DIR", expand(h, dir)) },
	})
	Register(Text{
		Name: "capture.recording_folder", On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return recordingFolder(h) },
		Check: folder,
		Write: func(h *Host, dir string) error { return setEnvironment(h, "OMARCHY_SCREENRECORD_DIR", expand(h, dir)) },
	})
	Register(Toggle{
		Name: "capture.recording", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) { return recording(h), nil },
	})
	Offer(Action{Name: "capture.screenshot", Takes: []Column{TextColumn("area")}, Run: func(h *Host, a Args) (string, error) {
		if !slices.Contains([]string{"smart", "region", "windows", "fullscreen"}, a.Text("area")) {
			return "", fmt.Errorf("there is no %q", a.Text("area"))
		}
		return "", h.LaunchWith(captureFolders(h), "omarchy-capture-screenshot", a.Text("area"))
	}})
	Offer(Action{Name: "capture.record", Takes: []Column{FlagColumn("sound"), FlagColumn("fullscreen")}, Run: func(h *Host, a Args) (string, error) {
		// The command is a switch, and would end the one there is.
		if recording(h) {
			return "", errors.New("the screen is being recorded already")
		}
		var args []string
		if a.Flag("sound") {
			args = append(args, "--with-desktop-audio")
		}
		if a.Flag("fullscreen") {
			args = append(args, "--fullscreen")
		}
		return "", h.LaunchWith(captureFolders(h), "omarchy-capture-screenrecording", args...)
	}})
	Offer(Action{Name: "capture.stop", Run: func(h *Host, _ Args) (string, error) {
		return "", slowly(h, "omarchy-capture-screenrecording", "--stop-recording")
	}})

	for name, d := range map[string]struct {
		command string
		offers  []known
	}{
		"defaults.browser":  {"omarchy-default-browser", browsers},
		"defaults.terminal": {"omarchy-default-terminal", terminals},
		"defaults.editor":   {"omarchy-default-editor", editors},
		"defaults.agent":    {"omarchy-default-agent", agents},
	} {
		Register(Choice{
			Name: name, On: Every(5 * time.Second), Keep: NoHistory,
			Find: func(h *Host) ([]Option, error) { return installed(h, d.command, d.offers) },
			Read: func(h *Host) (string, error) { return defaultApp(h, d.command, d.offers) },
			Write: func(h *Host, app string) error {
				if d.command == "omarchy-default-agent" { // without this it opens too
					return slowly(h, d.command, "--select", app)
				}
				return slowly(h, d.command, app)
			},
		})
	}
	Register(Table{
		Name: "agents.installed", On: Every(10 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), FlagColumn("connected"), FlagColumn("can_connect")},
		Read:    agentList,
	})
	Offer(Action{Name: "agents.connect", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Logs: func(h *Host, a Args) string {
		agents, _ := agentList(h)
		return switched(called(agents, "id", a.Text("id")), a)
	}, Run: connectAgent})

	Register(Table{
		Name: "environment.variables", On: Every(5 * time.Second), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("value"), FlagColumn("mine")},
		Read:    environment,
	})
	Offer(Action{Name: "environment.set", Takes: []Column{TextColumn("name"), TextColumn("value")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		return "Programs that you open from now on have it.", setEnvironment(h, a.Text("name"), a.Text("value"))
	}})
	Offer(Action{Name: "environment.remove", Takes: []Column{TextColumn("name")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		if hyprLine(h, "env."+a.Text("name")) == "" {
			return "", errors.New("Atmos did not set that one")
		}
		return "It is gone after the next login.", configure(h, "env."+a.Text("name"), "", func(*Host) bool { return true })
	}})

	Register(Table{
		Name: "atmos.trials", On: Trials, Key: "name",
		Columns: []Column{TextColumn("name"), NumberColumn("until", Moment), TextColumn("change").Optional()},
		Read:    (*Host).Trials,
	})
	Register(Table{
		Name: "atmos.changes", On: Log, Key: "id",
		Columns: []Column{TextColumn("id"), NumberColumn("at", Moment), TextColumn("when").Optional(), TextColumn("name"), TextColumn("was").Optional(), TextColumn("now")},
		Read:    changeLog,
	})
	// It lists what it would do, and asks.
	Offer(Action{Name: "atmos.reset", Run: func(h *Host, _ Args) (string, error) {
		return "Answer in the window that opens.", inTerminal(h, "atmos reset")
	}})
}

// changeLog is the log, with the date and time of each on the clock of this machine.
func changeLog(h *Host) ([]Row, error) {
	rows, err := h.Log()
	dated(h, rows)
	return rows, err
}

// dated adds to each row when it was.
func dated(h *Host, rows []Row) {
	// atmosd runs for weeks and keeps the time zone it was started in, so it is read each time.
	zone := time.UTC
	if data, err := h.File("/etc/localtime"); err == nil {
		if local, err := time.LoadLocationFromTZData("Local", data); err == nil {
			zone = local
		}
	}
	for _, row := range rows {
		row["when"] = time.UnixMilli(int64(row["at"].(float64))).In(zone).Format("Mon 2 Jan 2006, 15:04")
	}
}

// mounts lists file systems once each, by the shortest path: btrfs mounts one many times.
func mounts(h *Host) ([]Row, error) {
	out, err := h.Command("df", "-B1", "--output=source,fstype,size,used,avail,target", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs", "-x", "overlay")
	if out == "" && err != nil { // it also complains about places it may not look
		return nil, err
	}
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
		if had := by[f[0]]; had == nil || len(at) < len(had["path"].(string)) {
			by[f[0]] = Row{"path": at, "device": f[0], "kind": f[1], "size": bytes, "used": used, "free": free}
		}
	}
	var rows []Row
	for _, row := range by {
		rows = append(rows, row)
	}
	sortRows(rows, "path")
	return rows, nil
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
		// What is still to be written is written first, which takes long on a slow stick.
		_, err := h.Do(Do{Name: "udisksctl", Args: []string{"unmount", "--no-user-interaction", "-b", b.Path}, Within: 10 * time.Minute})
		if err != nil && strings.Contains(strings.ToLower(err.Error()), "busy") {
			return errors.New("a program still uses it. Close what you have open from it, and try again")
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
	return "You can take out " + name + " now.", nil
}

// drives lists whole disks with what they say about their own health, which UDisks may ask.
func drives(h *Host) ([]Row, error) {
	all, err := blocks(h)
	if err != nil {
		return nil, err
	}
	health := diskHealth(h)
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
		row := Row{"device": d.Name, "model": strings.TrimSpace(d.Model), "size": d.Size, "kind": kind, "health": "It doesn't say", "ejects": d.ejects()}
		for column, v := range health[d.Name] {
			row[column] = v
		}
		rows = append(rows, row)
	}
	sortRows(rows, "device")
	return rows, nil
}

// nvmeHealth is what an NVMe drive warns of. Heat passes, and is no reason to replace it.
func nvmeHealth(warnings []any) string {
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
		return "Failing: " + strings.Join(why, ", ")
	case hot:
		return "Too hot"
	}
	return "Good"
}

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
		number := func(v any) (float64, bool) { f, ok := v.(float64); return f, ok }
		if nvme := about["org.freedesktop.UDisks2.NVMe.Controller"]; nvme != nil {
			warnings, _ := nvme["SmartCriticalWarning"].([]any)
			row["health"] = nvmeHealth(warnings)
			if v, ok := number(nvme["SmartTemperature"]); ok && v > 0 {
				row["temperature"] = round(v-273.15, 1)
			}
			if v, ok := number(nvme["SmartPowerOnHours"]); ok && v > 0 {
				row["hours"] = v
			}
		}
		if ata := about["org.freedesktop.UDisks2.Drive.Ata"]; ata != nil && ata["SmartSupported"] == true {
			row["health"] = "Good"
			if ata["SmartFailing"] == true {
				row["health"] = "Failing"
			}
			if v, ok := number(ata["SmartTemperature"]); ok && v > 0 {
				row["temperature"] = round(v-273.15, 1)
			}
			if v, ok := number(ata["SmartPowerOnSeconds"]); ok && v > 0 {
				row["hours"] = math0(v / 3600)
			}
		}
		out[path.Base(at)] = row
	}
	return out
}

func math0(v float64) float64 { return round(v, 0) }

// entry is a .desktop file.
type entry map[string]string

func (e entry) yes(key string) bool { return strings.EqualFold(e[key], "true") }

func readEntry(h *Host, file string) (entry, error) {
	text, err := h.File(file)
	if err != nil {
		return nil, err
	}
	e := entry{}
	inside := false
	for l := range strings.Lines(string(text)) {
		l = strings.TrimSpace(l)
		if strings.HasPrefix(l, "[") {
			inside = l == "[Desktop Entry]"
			continue
		}
		if key, value, ok := strings.Cut(l, "="); inside && ok && !strings.HasPrefix(l, "#") {
			if key = strings.TrimSpace(key); e[key] == "" {
				e[key] = strings.TrimSpace(value)
			}
		}
	}
	return e, nil
}

var desktopShape = regexp.MustCompile(`^[\w][\w .@+-]*$`)

func desktopID(id string) error {
	if !desktopShape.MatchString(id) {
		return fmt.Errorf("%q is not the name of an app", id)
	}
	return nil
}

// appFolders in the order in which a file of the same name wins.
func appFolders(h *Host) map[string]string {
	return map[string]string{
		h.Home(".local/share/applications"): "You", "/var/lib/flatpak/exports/share/applications": "Flatpak", "/usr/share/applications": "Package",
	}
}

// appDirs are the folders with desktop entries. An entry in an earlier one goes before its namesakes.
func appDirs(h *Host) []string {
	return []string{h.Home(".local/share/applications"), "/var/lib/flatpak/exports/share/applications", "/usr/share/applications"}
}

func installedApps(h *Host) ([]Row, error) {
	startup, err := h.List(h.Home(".config/autostart"))
	if err != nil {
		return nil, err
	}
	folders, icons := appFolders(h), newIcons(h)
	seen := map[string]bool{}
	var rows []Row
	for _, dir := range appDirs(h) {
		names, err := h.List(dir)
		if err != nil {
			return nil, err
		}
		for _, file := range names {
			id, ok := strings.CutSuffix(file, ".desktop")
			if !ok || seen[id] {
				continue
			}
			seen[id] = true
			e, err := readEntry(h, path.Join(dir, file))
			if err != nil || e.yes("NoDisplay") || e.yes("Hidden") || e["Type"] != "Application" || e["Name"] == "" {
				continue
			}
			on := false
			if slices.Contains(startup, file) {
				if auto, err := readEntry(h, h.Home(".config/autostart/"+file)); err == nil {
					on = !auto.yes("Hidden")
				}
			}
			rows = append(rows, Row{"id": id, "name": e["Name"], "comment": e["Comment"], "source": folders[dir], "icon": icons.of(e["Icon"]), "at_login": on})
		}
	}
	sortRows(rows, "name", "id")
	return rows, nil
}

// startupApps lists what a login starts from autostart folders. A user's file of the same name
// replaces the system's, and Hidden=true turns it off.
func startupApps(h *Host) ([]Row, error) {
	icons := newIcons(h)
	by := map[string]Row{}
	for _, dir := range []string{"/etc/xdg/autostart", h.Home(".config/autostart")} {
		names, err := h.List(dir)
		if err != nil {
			return nil, err
		}
		for _, file := range names {
			id, ok := strings.CutSuffix(file, ".desktop")
			e, err := readEntry(h, path.Join(dir, file))
			if !ok || err != nil || !forHyprland(e) {
				continue
			}
			row := Row{"id": id, "name": cmp.Or(e["Name"], id), "command": e["Exec"], "icon": icons.of(e["Icon"]), "on": !e.yes("Hidden")}
			if had := by[id]; had != nil && e["Name"] == "" {
				row["name"], row["command"], row["icon"] = had["name"], had["command"], had["icon"]
			}
			by[id] = row
		}
	}
	var rows []Row
	for _, row := range by {
		rows = append(rows, row)
	}
	sortRows(rows, "name", "id")
	return rows, nil
}

func forHyprland(e entry) bool {
	names := func(key string) []string { return strings.Split(strings.Trim(e[key], ";"), ";") }
	if e["OnlyShowIn"] != "" {
		return slices.Contains(names("OnlyShowIn"), "Hyprland")
	}
	return !slices.Contains(names("NotShowIn"), "Hyprland")
}

const madeByAtmos = "X-Atmos=true"

func setStartup(h *Host, a Args) (string, error) {
	id, on := a.Text("id"), a.Flag("on")
	if err := desktopID(id); err != nil {
		return "", err
	}
	mine := h.Home(".config/autostart/" + id + ".desktop")
	system := "/etc/xdg/autostart/" + id + ".desktop"
	return "", h.Edit(mine, func(text string) (string, error) {
		switch {
		case on && h.Exists(system) && strings.Contains(text, madeByAtmos):
			return "", nil // without the user's file, the system's counts again
		case on && text != "":
			return withoutHidden(text), nil
		case on && h.Exists(system):
			return "", nil
		case on:
			for _, dir := range []string{h.Home(".local/share/applications"), "/var/lib/flatpak/exports/share/applications", "/usr/share/applications"} {
				if app, err := h.File(path.Join(dir, id+".desktop")); err == nil {
					return strings.Replace(string(app), "[Desktop Entry]\n", "[Desktop Entry]\n"+madeByAtmos+"\n", 1), nil
				}
			}
			return "", fmt.Errorf("there is no app called %s", id)
		case strings.Contains(text, madeByAtmos) && !h.Exists(system):
			return "", nil
		case text != "":
			return strings.Replace(withoutHidden(text), "[Desktop Entry]\n", "[Desktop Entry]\nHidden=true\n", 1), nil
		}
		return "[Desktop Entry]\n" + madeByAtmos + "\nHidden=true\n", nil
	})
}

var hiddenLine = regexp.MustCompile(`(?m)^Hidden=.*\n?`)

func withoutHidden(text string) string { return hiddenLine.ReplaceAllString(text, "") }

var (
	packageName = regexp.MustCompile(`^[a-z0-9@_+][a-z0-9@._+-]*$`)
	unitName    = regexp.MustCompile(`^[\w@][\w@:.\\-]*\.service$`)
	sizeText    = regexp.MustCompile(`^([\d.]+) (B|KiB|MiB|GiB)$`)
)

// packageFolder has a directory for every version of a package that is installed.
const packageFolder = "/var/lib/pacman/local"

// packages lists what was asked for by name, not what only came along with it.
func packages(h *Host) ([]Row, error) {
	out, err := h.Slow(15*time.Second, "pacman", "-Qei")
	if err != nil {
		return nil, err
	}
	foreign, _ := h.Slow(5*time.Second, "pacman", "-Qmq") // fails when there are none
	elsewhere := strings.Fields(foreign)
	var rows []Row
	for block := range strings.SplitSeq(out, "\n\n") {
		row := Row{"name": "", "version": "", "about": "", "size": 0.0, "source": "Omarchy or Arch"}
		for l := range strings.Lines(block) {
			field, value, _ := strings.Cut(l, " : ")
			value = strings.TrimSpace(value)
			switch strings.TrimSpace(field) {
			case "Name":
				row["name"] = value
			case "Version":
				row["version"] = value
			case "Description":
				row["about"] = value
			case "Installed Size":
				if f := sizeText.FindStringSubmatch(value); f != nil {
					v, _ := strconv.ParseFloat(f[1], 64)
					row["size"] = round(v*map[string]float64{"B": 1, "KiB": 1 << 10, "MiB": 1 << 20, "GiB": 1 << 30}[f[2]], 0)
				}
			}
		}
		if row["name"] == "" {
			continue
		}
		if slices.Contains(elsewhere, row["name"].(string)) {
			row["source"] = "Built or AUR"
		}
		rows = append(rows, row)
	}
	if flatpaks, err := h.Slow(5*time.Second, "flatpak", "list", "--app", "--columns=application,version,name,size"); err == nil {
		for l := range strings.Lines(flatpaks) {
			if f := strings.Split(strings.TrimRight(l, "\n"), "\t"); len(f) == 4 {
				rows = append(rows, Row{"name": f[0], "version": f[1], "about": f[2], "size": flatpakSize(f[3]), "source": "Flatpak"})
			}
		}
	}
	sortRows(rows, "name")
	return rows, nil
}

// flatpakSize reads `474.7 MB`, which Flatpak counts in thousands, or 0 when it can't.
func flatpakSize(text string) float64 {
	f := strings.Fields(text) // also parts at the space that doesn't break
	if len(f) != 2 {
		return 0
	}
	v, _ := strconv.ParseFloat(f[0], 64)
	return round(v*map[string]float64{"byte": 1, "bytes": 1, "kB": 1e3, "MB": 1e6, "GB": 1e9}[f[1]], 0)
}

func updates(h *Host) ([]Row, error) {
	// It ends with 2 when there is nothing.
	out, err := h.Slow(40*time.Second, "sh", "-c", `checkupdates --nocolor; [ $? -ne 1 ]`)
	if err != nil {
		return nil, fmt.Errorf("the package servers did not answer: %w", err)
	}
	var rows []Row
	for l := range strings.Lines(out) {
		if f := strings.Fields(l); len(f) == 4 && f[2] == "->" {
			rows = append(rows, Row{"name": f[0], "version": f[1], "available": f[3]})
		}
	}
	return rows, nil
}

const hookFolder = ".config/omarchy/hooks"

// hooks lists the scripts Omarchy runs after something happens. A .sample is off.
func hooks(h *Host) ([]Row, error) {
	names, err := h.List(h.Home(hookFolder))
	if err != nil {
		return nil, err
	}
	var rows []Row
	add := func(at, event string) {
		name := strings.TrimSuffix(path.Base(at), ".sample")
		rows = append(rows, Row{"path": at, "name": name, "event": event, "on": !strings.HasSuffix(at, ".sample")})
	}
	for _, name := range names {
		event, isFolder := strings.CutSuffix(name, ".d")
		if !isFolder {
			add(name, strings.TrimSuffix(name, ".sample"))
			continue
		}
		scripts, err := h.List(h.Home(hookFolder + "/" + name))
		if err != nil {
			return nil, err
		}
		for _, script := range scripts {
			add(name+"/"+script, event)
		}
	}
	sortRows(rows, "event", "name")
	return rows, nil
}

func findHook(h *Host, at string) (Row, error) {
	rows, err := hooks(h)
	if err != nil {
		return nil, err
	}
	for _, r := range rows {
		if r["path"] == at {
			return r, nil
		}
	}
	return nil, fmt.Errorf("there is no hook %q", at)
}

func setHook(h *Host, a Args) (string, error) {
	hook, err := findHook(h, a.Text("path"))
	if err != nil || hook["on"] == a.Flag("on") {
		return "", err
	}
	from := h.Home(hookFolder + "/" + a.Text("path"))
	to := from + ".sample"
	if a.Flag("on") {
		to = strings.TrimSuffix(from, ".sample")
	}
	if h.Exists(to) {
		return "", fmt.Errorf("there is already a %s", path.Base(to))
	}
	return "", h.Rename(from, to)
}

// jobFailed is how systemctl says that a service didn't do what it was asked.
var jobFailed = regexp.MustCompile(`^Job for \S+ (?:failed because )?(.+?)\.?$`)

// unserved is what systemctl said of a service, in words for people. They name it, as they are also
// read where it isn't in sight.
func unserved(verb, name string, err error) error {
	if err == nil {
		return nil
	}
	said := jobFailed.FindStringSubmatch(err.Error())
	if said == nil {
		return err
	}
	why := said[1]
	switch {
	case strings.Contains(why, "exited with error code"):
		why = "its program ended with an error"
	case strings.Contains(why, "fatal signal"):
		why = "its program crashed"
	case strings.Contains(why, "too often"):
		why = "it has failed too often in a short time"
	case strings.Contains(why, "watchdog"):
		why = "it stopped answering"
	case strings.Contains(why, "timeout") || why == "timed out":
		why = "it took too long"
	case strings.Contains(why, "unavailable resources"):
		why = "something that it needs is missing"
	case why == "failed" || why == "canceled":
		why = "systemd gives no reason"
	}
	did := "start"
	if verb == "stop" {
		did = "stop"
	}
	return fmt.Errorf("%s did not %s: %s", strings.TrimSuffix(name, ".service"), did, why)
}

func services(h *Host, user bool) ([]Row, error) {
	ask := func(into any, args ...string) error {
		if user {
			args = append([]string{"--user"}, args...)
		}
		return askJSON(h, into, "systemctl", append(args, "-o", "json")...)
	}
	var units []struct{ Unit, Load, Active, Sub, Description string }
	if err := ask(&units, "list-units", "--type=service", "--all"); err != nil {
		return nil, err
	}
	var files []struct {
		UnitFile string `json:"unit_file"`
		State    string
	}
	if err := ask(&files, "list-unit-files", "--type=service"); err != nil {
		return nil, err
	}
	starts := map[string]string{}
	for _, f := range files {
		starts[f.UnitFile] = f.State
	}
	var rows []Row
	listed := map[string]bool{}
	add := func(name, about, state string, running, failed bool) {
		listed[name] = true
		rows = append(rows, Row{
			"name": name, "about": about, "state": state, "running": running, "failed": failed,
			"at_start":   strings.HasPrefix(starts[name], "enabled"),
			"can_enable": slices.Contains([]string{"enabled", "disabled", "enabled-runtime"}, starts[name]),
		})
	}
	for _, u := range units {
		if u.Load == "loaded" {
			add(u.Unit, u.Description, u.Sub, u.Active == "active", u.Active == "failed")
		}
	}
	for _, f := range files { // what is installed and not loaded
		if !listed[f.UnitFile] && f.State == "disabled" && !strings.HasSuffix(f.UnitFile, "@.service") {
			add(f.UnitFile, "", "not running", false, false)
		}
	}
	sortRows(rows, "name")
	slices.SortStableFunc(rows, func(a, b Row) int {
		rank := func(r Row) int {
			switch {
			case r["failed"] == true:
				return 0
			case r["running"] == true:
				return 1
			}
			return 2
		}
		return rank(a) - rank(b)
	})
	return rows, nil
}

// luaDispatcher is how Hyprland writes what a shortcut of a Lua configuration does. Its argument
// is only a number of Hyprland's own.
var luaDispatcher = regexp.MustCompile(`^HL\.Dispatcher\((.+)\)$`)

// dispatched says what a shortcut without a description does, from Hyprland's name for it.
func dispatched(name, arg string) string {
	if f := luaDispatcher.FindStringSubmatch(name); f != nil {
		name, arg = f[1], ""
	}
	switch name {
	case "", "__lua":
		return ""
	case "exec", "execr", "exec_cmd", "exec_raw":
		if arg == "" {
			return "Runs a command"
		}
		return "Runs " + arg
	case "killactive", "window.close":
		return "Close the window"
	case "forcekillactive", "window.kill":
		return "Force the window to close"
	case "togglefloating", "window.float":
		return "Float the window, or tile it"
	case "fullscreen", "window.fullscreen":
		return "Fill the screen with the window"
	}
	words := strings.NewReplacer(".", " ", "_", " ").Replace(name)
	return strings.TrimSpace(strings.ToUpper(words[:1]) + words[1:] + " " + arg)
}

func shortcuts(h *Host) ([]Row, error) {
	var all []struct {
		Modmask     int
		Key         string
		Keycode     int
		Mouse       bool
		Submap      string
		Release     bool
		LongPress   bool
		Description string
		Dispatcher  string
		Arg         string
	}
	if err := h.Hyprland("binds", &all); err != nil {
		return nil, err
	}
	// Hyprland does everything that is bound to the same keys, unless one waits for them to be held
	// or let go.
	type press struct {
		text, submap    string
		release, longer bool
	}
	together := map[press][]Row{}
	var rows []Row
	seen := map[string]int{}
	for _, b := range all {
		does := cmp.Or(b.Description, dispatched(b.Dispatcher, b.Arg))
		// The lid of a laptop is bound like a key, but is none.
		if does == "" || strings.HasPrefix(b.Key, "switch:") {
			continue
		}
		var keys []string
		for _, m := range []struct {
			bit  int
			name string
		}{{64, "Super"}, {4, "Ctrl"}, {8, "Alt"}, {1, "Shift"}} {
			if b.Modmask&m.bit != 0 {
				keys = append(keys, m.name)
			}
		}
		key := b.Key
		if key == "" && b.Keycode > 0 {
			key = keycode(b.Keycode)
		}
		if name := keyNames[strings.ToLower(key)]; name != "" {
			key = name
		} else if len(key) > 1 && strings.ToUpper(key) == key || len(key) == 1 {
			key = strings.ToUpper(key[:1]) + strings.ToLower(key[1:])
		}
		text := strings.Join(append(keys, strings.TrimPrefix(key, "XF86")), " + ")
		id := strings.TrimSpace(text + " " + b.Submap)
		if seen[id]++; seen[id] > 1 {
			id += " " + strconv.Itoa(seen[id])
		}
		row := Row{"id": id, "keys": text, "does": does, "also": ""}
		rows = append(rows, row)
		of := press{text, b.Submap, b.Release, b.LongPress}
		together[of] = append(together[of], row)
	}
	for _, same := range together {
		for i, row := range same {
			var others []string
			for j, other := range same {
				if j != i {
					others = append(others, other["does"].(string))
				}
			}
			row["also"] = strings.Join(others, ", ")
		}
	}
	return rows, nil
}

var keyNames = map[string]string{
	"return": "Enter", "space": "Space", "escape": "Esc", "backspace": "Backspace", "print": "Print", "comma": ",", "period": ".", "slash": "/",
	"minus": "-", "equal": "=", "semicolon": ";", "apostrophe": "'", "grave": "`", "bracketleft": "[", "bracketright": "]",
	"mouse:272": "Left button", "mouse:273": "Right button", "mouse:274": "Middle button", "mouse_down": "Scroll down", "mouse_up": "Scroll up",
	"left": "Left", "right": "Right", "up": "Up", "down": "Down", "tab": "Tab", "delete": "Delete",
}

// keycode names the keys that Omarchy binds by position.
func keycode(code int) string {
	switch {
	case code >= 10 && code <= 18:
		return strconv.Itoa(code - 9)
	case code == 19:
		return "0"
	case code == 20:
		return "-"
	case code == 21:
		return "="
	case code == 34:
		return "["
	case code == 35:
		return "]"
	case code == 49:
		return "`"
	case code == 59:
		return ","
	case code == 60:
		return "."
	case code == 61:
		return "/"
	case code == 201: // F23, which is what the key of this name sends
		return "Copilot"
	}
	return "key " + strconv.Itoa(code)
}

func folder(dir string) error {
	if err := oneLine(dir); err != nil {
		return err
	}
	if !strings.HasPrefix(dir, "/") && !strings.HasPrefix(dir, "~/") {
		return errors.New("write the whole path, from / or ~/")
	}
	return nil
}

// chosen is the whole path of a file that someone chose or typed.
func chosen(h *Host, file string) (string, error) {
	if err := folder(file); err != nil {
		return "", err
	}
	return expand(h, file), nil
}

func expand(h *Host, dir string) string {
	if rest, ok := strings.CutPrefix(dir, "~/"); ok {
		dir = h.Home(rest)
	}
	return path.Clean(dir)
}

var userDirs = regexp.MustCompile(`(?m)^XDG_(\w+)_DIR="\$HOME/([^"]*)"`)

// A folder set in omasnap's own settings.
var omasnapFolder = regexp.MustCompile(`(?m)^\s*directory\s*=\s*(.+?)\s*$`)

// screenshotFolder is where omasnap, which takes Omarchy's screenshots, puts them.
func screenshotFolder(h *Host) (string, error) {
	if dir, ok := setHere(h, "OMARCHY_SCREENSHOT_DIR"); ok {
		return dir, nil
	}
	text, err := h.Text(h.Home(".config/omasnap/omasnap.conf"))
	if found := omasnapFolder.FindStringSubmatch(text); found != nil {
		return expand(h, found[1]), err
	}
	pictures, also := userFolder(h, "PICTURES")
	return pictures + "/Screenshots", errors.Join(err, also)
}

func recordingFolder(h *Host) (string, error) {
	if dir, ok := setHere(h, "OMARCHY_SCREENRECORD_DIR"); ok {
		return dir, nil
	}
	return userFolder(h, "VIDEOS")
}

func userFolder(h *Host, usual string) (string, error) {
	text, err := h.Text(h.Home(".config/user-dirs.dirs"))
	for _, found := range userDirs.FindAllStringSubmatch(text, -1) {
		if found[1] == usual {
			return h.Home(found[2]), err
		}
	}
	return h.Home(titled(strings.ToLower(usual))), err
}

// captureFolders goes along with a capture started from here: what is already running, atmosd
// too, doesn't have a variable that was set since.
func captureFolders(h *Host) []string {
	var out []string
	for _, variable := range []string{"OMARCHY_SCREENSHOT_DIR", "OMARCHY_SCREENRECORD_DIR"} {
		if dir, ok := setHere(h, variable); ok {
			out = append(out, variable+"="+dir)
		}
	}
	return out
}

var (
	variableName = regexp.MustCompile(`^[A-Za-z_][A-Za-z0-9_]*$`)
	envLine      = regexp.MustCompile(`^hl\.env\("(\w+)", (".*")\)$`)
	// Changing these from here could keep the desktop from starting.
	untouchable = []string{"PATH", "HOME", "USER", "SHELL", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "HYPRLAND_INSTANCE_SIGNATURE", "LD_PRELOAD", "LD_LIBRARY_PATH"}
)

func setHere(h *Host, variable string) (string, bool) {
	found := envLine.FindStringSubmatch(hyprLine(h, "env."+variable))
	if found == nil {
		return "", false
	}
	var value string
	err := json.Unmarshal([]byte(found[2]), &value) // Lua's text is written the same way here
	return value, err == nil
}

func setEnvironment(h *Host, name, value string) error {
	switch {
	case !variableName.MatchString(name):
		return errors.New("a name is letters, digits and underscores")
	case slices.Contains(untouchable, name):
		return fmt.Errorf("%s is left alone: a wrong value could keep the desktop from starting", name)
	case strings.ContainsAny(value, "\n\r\x00"):
		return errOneLine
	}
	return configure(h, "env."+name, "hl.env("+luaText(name)+", "+luaText(value)+")", func(*Host) bool { return true })
}

func environment(h *Host) ([]Row, error) {
	var rows []Row
	text, err := h.Text(h.Home(hyprFile))
	if err != nil {
		return nil, err
	}
	mine := map[string]bool{}
	for l := range strings.Lines(text) {
		if _, name, ok := strings.Cut(strings.TrimSpace(l), hyprMark+"env."); ok {
			value, _ := setHere(h, name)
			mine[name] = true
			rows = append(rows, Row{"name": name, "value": value, "mine": true})
		}
	}
	for _, l := range h.Environment() {
		name, value, _ := strings.Cut(l, "=")
		if mine[name] || name == "LC_ALL" || secret.MatchString(name) {
			continue
		}
		rows = append(rows, Row{"name": name, "value": value, "mine": false})
	}
	sortRows(rows, "name")
	return rows, nil
}

// secret is what is never shown: a window can be seen, shared and photographed.
var secret = regexp.MustCompile(`(?i)(token|secret|passw|api_?key|credential|private)`)

type known struct{ value, label, command string }

var (
	browsers = []known{
		{"chromium", "Chromium", "chromium"}, {"chrome", "Chrome", "google-chrome-stable"}, {"brave", "Brave", "brave"},
		{"brave-origin", "Brave Origin", "brave-origin"}, {"edge", "Edge", "microsoft-edge-stable"}, {"firefox", "Firefox", "firefox"},
		{"zen", "Zen", "zen-browser"}, {"ladybird", "Ladybird", "ladybird"},
	}
	terminals = []known{
		{"ghostty", "Ghostty", "ghostty"}, {"alacritty", "Alacritty", "alacritty"}, {"kitty", "Kitty", "kitty"}, {"foot", "Foot", "foot"},
	}
	editors = []known{
		{"nvim", "Neovim", "nvim"}, {"plain", "Plain", "plain"}, {"code", "VS Code", "code"}, {"cursor", "Cursor", "cursor"},
		{"zed", "Zed", "zeditor"}, {"sublime_text", "Sublime Text", "subl"}, {"helix", "Helix", "helix"}, {"vim", "Vim", "vim"},
		{"emacs", "Emacs", "emacs"},
	}
	agents = []known{
		{"claude", "Claude Code", "claude"}, {"codex", "Codex", "codex"}, {"opencode", "OpenCode", "opencode"}, {"pi", "Pi", "pi"},
		{"crush", "Crush", "crush"}, {"grok", "Grok", "grok"},
	}
)

// installed offers what is on this machine, and what is set now even if it isn't known here.
func installed(h *Host, command string, offers []known) ([]Option, error) {
	now, err := defaultApp(h, command, offers)
	if err != nil {
		now = ""
	}
	var options []Option
	looks := programLooks(h)
	for _, k := range offers {
		if h.Has(k.command) || k.value == now {
			options = append(options, Option{Value: k.value, Label: k.label, Icon: looks(k.command).icon})
		}
	}
	if now != "" && !slices.ContainsFunc(options, func(o Option) bool { return o.Value == now }) {
		options = append(options, opt(now, titled(strings.TrimSuffix(now, ".desktop"))))
	}
	return options, nil
}

// recording is whether the screen is being recorded, by whatever began it.
func recording(h *Host) bool {
	_, err := h.Command("omarchy-capture-screenrecording", "--status")
	return err == nil
}

// runners open what isn't theirs, so that an entry with one says nothing of what else it runs.
var runners = []string{"sh", "bash", "zsh", "fish", "env", "python", "python3", "node", "java", "perl", "ruby", "flatpak", "xdg-open", "gtk-launch"}

// switched is what was switched, for the log.
func switched(what string, a Args) string {
	if a.Flag("on") {
		return what + ": On"
	}
	return what + ": Off"
}

// look is how people know a program: the name and the icon of the app that it is, or "" for each that
// it doesn't have.
type look struct{ name, icon string }

// programLooks finds how a program looks by any of its names.
func programLooks(h *Host) func(names ...string) look {
	opened, called, shortest := map[string]look{}, map[string]look{}, map[string]int{}
	for _, dir := range appDirs(h) {
		files, _ := h.List(dir)
		for _, file := range files {
			id, ok := strings.CutSuffix(file, ".desktop")
			if !ok {
				continue
			}
			e, err := readEntry(h, path.Join(dir, file))
			words := strings.Fields(e["Exec"])
			if err != nil || e["Icon"] == "" || len(words) == 0 {
				continue
			}
			// Nobody knows by its name what no menu has.
			if e.yes("NoDisplay") {
				e["Name"] = ""
			}
			// Others open it with more to do, such as a web app its browser.
			program := strings.ToLower(path.Base(strings.Trim(words[0], `"`)))
			if was := shortest[program]; (was == 0 || len(words) < was) && !slices.Contains(runners, program) {
				app := look{e["Name"], e["Icon"]}
				// Where nothing else opens a browser, a web app has its icon but not its name.
				if slices.ContainsFunc(words[1:], func(word string) bool { return !strings.HasPrefix(word, "%") }) {
					app.name = ""
				}
				opened[program], shortest[program] = app, len(words)
			}
			// What runs may be called otherwise: google-chrome-stable is chrome, of com.google.Chrome.
			for _, name := range []string{id[strings.LastIndexByte(id, '.')+1:], e["StartupWMClass"]} {
				if name = strings.ToLower(name); called[name] == (look{}) && !slices.Contains(runners, name) {
					called[name] = look{e["Name"], e["Icon"]}
				}
			}
		}
	}
	icons := newIcons(h)
	return func(names ...string) look {
		var found look
		for _, by := range []map[string]look{opened, called} {
			for _, name := range names {
				app, ok := by[strings.ToLower(name)]
				if !ok || name == "" {
					continue
				}
				if found.icon == "" {
					found.icon = icons.of(app.icon)
				}
				found.name = cmp.Or(found.name, app.name)
			}
		}
		return found
	}
}

func defaultApp(h *Host, command string, offers []known) (string, error) {
	now, err := line(h, command)
	if err == nil && now == "" {
		err = Absent("none is set")
	}
	for _, k := range offers { // it may answer with the program's name
		if now == k.command {
			return k.value, err
		}
	}
	return now, err
}
