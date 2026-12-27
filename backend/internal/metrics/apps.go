package metrics

import (
	"cmp"
	"fmt"
	"path"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "apps.installed", On: EveryAnd(10*time.Second, drawnIcons, ".local/share/applications/"), Key: "id",
		Columns: []Column{
			TextColumn("id"), TextColumn("name"), TextColumn("comment"), TextColumn("source"), TextColumn("icon"), FlagColumn("at_login"),
			// What a shortcut runs to open it, as Omarchy's own launcher does.
			TextColumn("command"), TextColumn("uninstalls").Optional(),
		},
		Read: installedApps, Within: previewing + previewWithin,
	})
	Register(Table{
		Name: "apps.startup", On: EveryAnd(5*time.Second, drawnIcons, ".config/autostart/"), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("command"), TextColumn("icon"), FlagColumn("on"), TextColumn("comment").Optional()},
		Read:    startupApps, Within: previewing + previewWithin,
	})
	Offer(Action{Name: "apps.open", Takes: []Column{TextColumn("id")}, Run: func(h *Host, a Args) (string, error) {
		if err := desktopID(a.Text("id")); err != nil {
			return "", err
		}
		return "", h.Launch("gtk-launch", a.Text("id"))
	}})
	Offer(Action{Name: "apps.uninstall", Queue: "apps", Takes: []Column{TextColumn("id")}, Run: uninstall})
	Offer(Action{Name: "apps.set_startup", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Table: "apps.startup", Run: setStartup,
		Changes: func(h *Host, a Args) (Effect, error) {
			starting, err := startupApps(h)
			all, _ := installedApps(h) // for its name
			on := rowOf(starting, "id", a.Text("id")).Flag("on")
			return turned("apps.set_startup", called(append(starting, all...), "id", a.Text("id")), on, err == nil, a), nil
		}})
}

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

// plainProgram is a name or a path without quotes, variables or anything else to work out.
var plainProgram = regexp.MustCompile(`^/?[\w.+-][\w./+-]*$`)

// starts is whether the program of an entry is there. Some entries stay when a program is removed, and
// nothing happens when they are opened. One that can't be told is taken to be there.
func (e entry) starts(h *Host) bool {
	first, _, _ := strings.Cut(e["Exec"], " ")
	for _, program := range []string{e["TryExec"], first} {
		if !plainProgram.MatchString(program) {
			continue
		}
		if strings.Contains(program, "/") {
			if path.IsAbs(program) && !h.Exists(program) {
				return false
			}
		} else if !h.Has(program) {
			return false
		}
	}
	return true
}

// Without a comma: see idsIn.
var desktopShape = regexp.MustCompile(`^[\p{L}\p{N}_][\p{L}\p{M}\p{N}_ .@+&'()!-]*$`)

func desktopID(id string) error {
	if !desktopShape.MatchString(id) {
		return fmt.Errorf("%q is not the name of an app", id)
	}
	return nil
}

// appFolder is a folder with desktop entries, and whom those are from.
type appFolder struct{ path, from string }

// appFolders are all of them. An entry in an earlier one goes before its namesakes.
func appFolders(h *Host) []appFolder {
	return []appFolder{
		{h.Home(".local/share/applications"), "You"}, {h.Home(ownFlatpaks + "/applications"), "Flatpak"},
		{flatpaks + "/applications", "Flatpak"}, {packagedApps, "Package"},
	}
}

// A login starts what has a desktop entry in one of these. The user's goes before the system's.
const (
	ownAutostart    = ".config/autostart"
	systemAutostart = "/etc/xdg/autostart"
)

// launchers are the names of the desktop entries in a folder, without their ending.
func launchers(h *Host, dir string) ([]string, error) {
	files, err := h.List(dir)
	var ids []string
	for _, file := range files {
		if id, ok := strings.CutSuffix(file, ".desktop"); ok {
			ids = append(ids, id)
		}
	}
	return ids, err
}

func installedApps(h *Host) ([]Row, error) {
	atLogin, err := startsAtLogin(h)
	if err != nil {
		return nil, err
	}
	icons := newIcons(h)
	seen := map[string]bool{}
	var rows []Row
	for _, folder := range appFolders(h) {
		ids, err := launchers(h, folder.path)
		if err != nil {
			return nil, err
		}
		for _, id := range ids {
			if seen[id] {
				continue
			}
			seen[id] = true
			file := id + ".desktop"
			e, err := readEntry(h, path.Join(folder.path, file))
			if err != nil || e.yes("NoDisplay") || e.yes("Hidden") || e["Type"] != "Application" || e["Name"] == "" || !e.starts(h) {
				continue
			}
			row := Row{"id": id, "name": e["Name"], "comment": e["Comment"], "source": folder.from, "icon": icons.of(e["Icon"]), "at_login": atLogin(file), "command": "uwsm-app -- gtk-launch -- " + shellWord(file)}
			say(row, "uninstalls", e.uninstalls(h, folder.path, id))
			rows = append(rows, row)
		}
	}
	sortRows(rows, "name", "id")
	return rows, nil
}

var plainWord = regexp.MustCompile(`^[\w.-]+$`)

// shellWord is a text as a shell takes it for one word.
func shellWord(text string) string {
	if plainWord.MatchString(text) {
		return text
	}
	return "'" + strings.ReplaceAll(text, "'", `'\''`) + "'"
}

const packagedApps = "/usr/share/applications"

// Flatpak puts the launchers and icons of its apps in these. It has some for everybody, and some for one user, who
// needs no password for them.
const (
	flatpaks    = "/var/lib/flatpak/exports/share"
	ownFlatpaks = ".local/share/flatpak/exports/share"
)

// What an app is uninstalled as.
const (
	appOfWeb      = "web app"
	appOfPackage  = "package"
	appOfTerminal = "terminal app"
	appOfFlatpak  = "Flatpak app"
	// Only its launcher can go: nobody knows what else belongs to what a script or the user has set up.
	appOfLauncher = "launcher"
)

// ofWebApp and ofTerminalApp are how Omarchy's own commands tell what they may remove.
var (
	ofWebApp      = regexp.MustCompile(`omarchy-launch-webapp|omarchy-webapp-handler`)
	ofTerminalApp = regexp.MustCompile(`(\$TERMINAL|xdg-terminal-exec)\s(.*\s)?-e\s`)
)

// uninstalls is what an app is uninstalled as, or "" when it can't be.
func (e entry) uninstalls(h *Host, dir, id string) string {
	flatpak, _ := flatpakOf(h, id)
	switch {
	case dir == h.Home(".local/share/applications") && ofWebApp.MatchString(e["Exec"]):
		return appOfWeb
	case flatpak != "" && dir != packagedApps:
		return appOfFlatpak
	case dir == packagedApps || h.Exists(path.Join(packagedApps, id+".desktop")):
		return appOfPackage
	case dir == h.Home(".local/share/applications") && ofTerminalApp.MatchString(e["Exec"]):
		return appOfTerminal
	case dir == h.Home(".local/share/applications"):
		return appOfLauncher
	}
	return ""
}

// flatpakName is one that needs no quotes, and can't be an option.
var flatpakName = regexp.MustCompile(`^[A-Za-z_][\w-]*(\.[\w-]+)+$`)

// flatpakOf is the Flatpak app that a launcher is of, and the option for where it is installed, or "".
func flatpakOf(h *Host, id string) (app, where string) {
	for _, in := range [][2]string{{h.Home(ownFlatpaks), "--user"}, {flatpaks, "--system"}} {
		file := path.Join(in[0], "applications", id+".desktop")
		if !h.Exists(file) {
			continue
		}
		// An app can have several launchers. Flatpak notes in each whose it is.
		if e, err := readEntry(h, file); err == nil && flatpakName.MatchString(e["X-Flatpak"]) {
			return e["X-Flatpak"], in[1]
		}
	}
	return "", ""
}

func uninstall(h *Host, a Args) (string, error) {
	id := a.Text("id")
	if err := desktopID(id); err != nil {
		return "", err
	}
	all, err := installedApps(h)
	if err != nil {
		return "", err
	}
	at := slices.IndexFunc(all, func(r Row) bool { return r["id"] == id })
	if at < 0 {
		return "", fmt.Errorf("there is no app called %s", id)
	}
	switch way := all[at]["uninstalls"]; way {
	case appOfWeb, appOfTerminal, appOfLauncher:
		// The login would go on to open it.
		mine, err := h.Text(h.Home(path.Join(ownAutostart, id+".desktop")))
		if err != nil {
			return "", err
		}
		if strings.Contains(mine, madeByAtmos) {
			if _, err := setStartup(h, Args{"id": id, "on": false}); err != nil {
				return "", err
			}
		}
		switch way {
		case appOfTerminal:
			return "", h.Run("omarchy-tui-remove", id)
		case appOfLauncher:
			return "", throwAway(h, h.Home(".local/share/applications/"+id+".desktop"))
		}
		return "", h.Run("omarchy-webapp-remove", id)
	case appOfPackage:
		owner, err := h.Command("pacman", "-Qqo", path.Join(packagedApps, id+".desktop"))
		owner = strings.TrimSpace(owner)
		if err != nil || !packageName.MatchString(owner) {
			return "", fmt.Errorf("no package has %s, so it can't be uninstalled here", all[at]["name"])
		}
		return "Confirm in the terminal window that opens.", inTerminal(h, "sudo pacman -Rns "+owner)
	case appOfFlatpak:
		app, where := flatpakOf(h, id)
		if app == "" {
			return "", fmt.Errorf("Flatpak has no app called %s", all[at]["name"])
		}
		return "Confirm in the terminal window that opens.", inTerminal(h, "flatpak uninstall "+where+" "+app)
	}
	return "", fmt.Errorf("%s can't be uninstalled here", all[at]["name"])
}

// startsAtLogin tells whether a login starts what has this file. See startupApps.
func startsAtLogin(h *Host) (func(file string) bool, error) {
	dirs := []string{h.Home(ownAutostart), systemAutostart}
	var files [2][]string
	for i, dir := range dirs {
		var err error
		if files[i], err = h.List(dir); err != nil {
			return nil, err
		}
	}
	return func(file string) bool {
		for i, dir := range dirs {
			if slices.Contains(files[i], file) {
				e, err := readEntry(h, path.Join(dir, file))
				return err == nil && !e.yes("Hidden") && forHyprland(e)
			}
		}
		return false
	}, nil
}

// startupApps lists what a login starts from autostart folders. A user's file goes before the system's of the same
// name, and Hidden=true turns it off.
func startupApps(h *Host) ([]Row, error) {
	icons := newIcons(h)
	by := map[string]Row{}
	for _, dir := range []string{systemAutostart, h.Home(ownAutostart)} {
		ids, err := launchers(h, dir)
		if err != nil {
			return nil, err
		}
		for _, id := range ids {
			e, err := readEntry(h, path.Join(dir, id+".desktop"))
			if err != nil || !forHyprland(e) {
				continue
			}
			// A user's file that only turns the system's off says nothing of its own.
			if !e.starts(h) || by[id] == nil && e["Exec"] == "" {
				delete(by, id)
				continue
			}
			row := Row{"id": id, "name": cmp.Or(e["Name"], id), "command": e["Exec"], "icon": icons.of(e["Icon"]), "on": !e.yes("Hidden")}
			if e["Comment"] != "" {
				row["comment"] = e["Comment"]
			}
			if had := by[id]; had != nil && e["Name"] == "" {
				had["on"] = row["on"]
				row = had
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

const (
	entryHead   = "[Desktop Entry]\n"
	madeByAtmos = "X-Atmos=true"
)

func setStartup(h *Host, a Args) (string, error) {
	id, on := a.Text("id"), a.Flag("on")
	if err := desktopID(id); err != nil {
		return "", err
	}
	file := id + ".desktop"
	mine, system := h.Home(path.Join(ownAutostart, file)), path.Join(systemAutostart, file)
	return "", h.Edit(mine, func(text string) (string, error) {
		if on {
			return startingEntry(h, id, text, h.Exists(system))
		}
		return idleEntry(text, h.Exists(system)), nil
	})
}

// startingEntry is the user's own file for an app that opens at login. text is what is in it now, and system whether the
// system has one, which counts where the user has none.
func startingEntry(h *Host, id, text string, system bool) (string, error) {
	switch {
	case system && (text == "" || strings.Contains(text, madeByAtmos)):
		return "", nil
	case text != "":
		return withoutHidden(text), nil
	}
	for _, folder := range appFolders(h) {
		if app, err := h.File(path.Join(folder.path, id+".desktop")); err == nil {
			return headed(string(app), madeByAtmos), nil
		}
	}
	return "", fmt.Errorf("there is no app called %s", id)
}

// idleEntry is that file for one that doesn't.
func idleEntry(text string, system bool) string {
	switch {
	case !system && (text == "" || strings.Contains(text, madeByAtmos)):
		return ""
	case text != "":
		return headed(withoutHidden(text), "Hidden=true")
	}
	return entryHead + madeByAtmos + "\nHidden=true\n"
}

// These find what readEntry does, which goes by neither the space around it nor the ends of the lines.
var (
	headLine   = regexp.MustCompile(`(?m)^[^\S\n]*\[Desktop Entry\][^\S\n]*\n`)
	hiddenLine = regexp.MustCompile(`(?m)^[^\S\n]*Hidden[^\S\n]*=.*\n?`)
)

// headed puts a line at the start of an entry.
func headed(text, line string) string {
	at := headLine.FindStringIndex(text)
	if at == nil {
		return text
	}
	return text[:at[1]] + line + "\n" + text[at[1]:]
}

func withoutHidden(text string) string { return hiddenLine.ReplaceAllString(text, "") }

// runners open what isn't theirs, so that an entry with one says nothing of what else it runs.
var runners = []string{"sh", "bash", "zsh", "fish", "env", "python", "python3", "node", "java", "perl", "ruby", "flatpak", "xdg-open", "gtk-launch"}

// look is how people know a program: the name and the icon of the app that it is, or "" for each that
// it doesn't have.
type look struct{ name, icon string }

// looks is how all programs look that an app of the menu, or a hidden one, runs.
type looks struct {
	// opened is by the program that is run, and called by the names that it may have while it does.
	opened, called map[string]look
	// words is how many the command of the app has that opened is of. Others open it with more to do, such as a web
	// app its browser.
	words map[string]int
	// hidden is what those run that no menu has, by what they are called.
	hidden map[string]string
	icons  *icons
}

// programLooks finds how a program looks by any of its names.
func programLooks(h *Host) func(names ...string) look {
	all := looks{map[string]look{}, map[string]look{}, map[string]int{}, map[string]string{}, newIcons(h)}
	for _, folder := range appFolders(h) {
		ids, _ := launchers(h, folder.path)
		for _, id := range ids {
			if e, err := readEntry(h, path.Join(folder.path, id+".desktop")); err == nil {
				all.add(id, e)
			}
		}
	}
	// com.google.Chrome is not in the menu, but google-chrome is, and opens the same.
	for name, program := range all.hidden {
		if app := all.called[name]; app.name == "" {
			all.called[name] = look{all.opened[program].name, app.icon}
		}
	}
	return all.of
}

func (l looks) add(id string, e entry) {
	words := strings.Fields(e["Exec"])
	if e["Icon"] == "" || len(words) == 0 {
		return
	}
	app := look{e["Name"], e["Icon"]}
	// Nobody knows by its name what no menu has.
	if e.yes("NoDisplay") {
		app.name = ""
	}
	program := strings.ToLower(path.Base(strings.Trim(words[0], `"`)))
	does := slices.ContainsFunc(words[1:], func(word string) bool { return !strings.HasPrefix(word, "%") })
	was := l.words[program]
	better := was == 0 || len(words) < was || len(words) == was && l.opened[program].name == ""
	if better && !slices.Contains(runners, program) {
		l.opened[program], l.words[program] = app, len(words)
		// Where nothing else opens a browser, a web app has its icon but not its name.
		if does {
			l.opened[program] = look{"", app.icon}
		}
	}
	// What runs may be called otherwise: google-chrome-stable is chrome, of com.google.Chrome.
	for _, name := range []string{id[strings.LastIndexByte(id, '.')+1:], e["StartupWMClass"]} {
		if name = strings.ToLower(name); l.called[name] != (look{}) || slices.Contains(runners, name) {
			continue
		}
		l.called[name] = app
		if app.name == "" && !does {
			l.hidden[name] = program
		}
	}
}

func (l looks) of(names ...string) look {
	names = slices.DeleteFunc(names, func(name string) bool { return name == "" })
	// Omarchy has an entry for each coding agent, by the agent's own name.
	for _, name := range slices.Clone(names) {
		names = append(names, "omarchy-agent-"+name)
	}
	var found look
	for _, by := range []map[string]look{l.opened, l.called} {
		for _, name := range names {
			app, ok := by[strings.ToLower(name)]
			if !ok {
				continue
			}
			if found.icon == "" {
				found.icon = l.icons.of(app.icon)
			}
			found.name = cmp.Or(found.name, app.name)
		}
	}
	return found
}
