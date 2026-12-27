package metrics

import (
	"cmp"
	"path"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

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
