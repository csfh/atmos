package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "environment.variables", On: Every(5 * time.Second), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("value"), FlagColumn("mine"), FlagColumn("secret"), TextColumn("file").Optional()},
		Read:    environment,
	})
	Offer(Action{Name: "environment.set", Takes: []Column{TextColumn("name"), TextColumn("value")}, Changes: variable, Run: func(h *Host, a Args) (string, error) {
		return "Applies to programs you open from now on.", setEnvironment(h, a.Text("name"), a.Text("value"))
	}})
	Offer(Action{Name: "environment.remove", Takes: []Column{TextColumn("name")}, Changes: variable, Run: func(h *Host, a Args) (string, error) {
		if hyprLine(h, "env."+a.Text("name")) == "" {
			return "", errors.New("this variable wasn't set in Atmos")
		}
		return "The variable is removed the next time you log in.", configure(h, "env."+a.Text("name"), "", nil)
	}})
	Offer(Action{Name: "environment.edit", Takes: []Column{TextColumn("name")}, Run: func(h *Host, a Args) (string, error) {
		rows, err := environment(h)
		if err != nil {
			return "", err
		}
		for _, r := range rows {
			if file, ok := r["file"].(string); ok && r["name"] == a.Text("name") {
				return "", h.Launch("omarchy-launch-editor", h.Home(strings.TrimPrefix(file, "~/")))
			}
		}
		return "", fmt.Errorf("no file of yours sets %s any more", a.Text("name"))
	}})
}

var (
	variableName = regexp.MustCompile(`^[A-Za-z_][A-Za-z0-9_]*$`)
	envLine      = regexp.MustCompile(`^hl\.env\("(\w+)", (".*")\)$`)
	// Changing these from here could keep the desktop from starting.
	untouchable = []string{"PATH", "HOME", "USER", "SHELL", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "HYPRLAND_INSTANCE_SIGNATURE", "LD_PRELOAD", "LD_LIBRARY_PATH"}
)

// variable is what becomes of one. One that isn't set in Atmos is only covered by its own, so taking that away brings
// it back. Any may hold a password or a key.
func variable(h *Host, a Args) (Effect, error) {
	name := a.Text("name")
	does := Effect{Of: name, Undo: Back("environment.remove", Args{"name": name}), Secret: true}
	if was, mine := setHere(h, name); mine {
		does.Undo = Back("environment.set", Args{"name": name, "value": was})
	}
	return does, nil
}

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
		return About("name", errors.New("a name can only contain letters, digits, and underscores"))
	case slices.Contains(untouchable, name):
		return About("name", fmt.Errorf("%s can't be changed here, because a wrong value could keep the desktop from starting", name))
	case strings.ContainsAny(value, "\n\r\x00"):
		return About("value", errOneLine)
	}
	return configure(h, "env."+name, "hl.env("+luaText(name)+", "+luaText(value)+")", nil)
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
			rows = append(rows, Row{"name": name, "value": value, "mine": true, "secret": isSecret(name, value)})
		}
	}
	files := setIn(h)
	for _, l := range h.Environment() {
		name, value, _ := strings.Cut(l, "=")
		if mine[name] || name == "LC_ALL" {
			continue
		}
		file := files(name, value)
		hidden := isSecret(name, value)
		if hidden {
			value = "" // Nothing here needs it.
		}
		row := Row{"name": name, "value": value, "mine": false, "secret": hidden}
		if file != "" {
			row["file"] = file
		}
		rows = append(rows, row)
	}
	sortRows(rows, "name")
	return rows, nil
}

var (
	shellLine = regexp.MustCompile(`^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)=(.*)$`)
	luaLine   = regexp.MustCompile(`^\s*hl\.env\(\s*["'](\w+)["']\s*,\s*(?:"([^"\\]*)"|'([^'\\]*)')\s*[,)]`)
	// What stands after the = when that is the value as it is, with nothing in it for a shell to work out.
	plainValue = regexp.MustCompile("^(?:\"([^\"$`\\\\]*)\"|'([^']*)'|([^\\s\"'$`\\\\;&|]*))\\s*(?:\\s#.*)?$")
)

// setIn tells the file of the user's that a variable has its value from, or "". Those that are read later at
// login stand later here, as theirs is the value that stays. A file with another value than the variable has
// didn't set it: it may have been changed since, or is never read.
func setIn(h *Host) func(name, value string) string {
	type line struct{ name, value, file string }
	var lines []line
	read := func(file string, of func(string) (name, value string, ok bool)) {
		text, _ := h.Text(h.Home(file)) // One that can't be read is told nothing about.
		for l := range strings.Lines(text) {
			if name, value, ok := of(strings.TrimRight(l, "\r\n")); ok {
				lines = append(lines, line{name, value, "~/" + file})
			}
		}
	}
	all := func(folder, ending string, of func(string) (name, value string, ok bool)) {
		names, _ := h.List(h.Home(folder))
		for _, name := range names {
			if file := folder + "/" + name; strings.HasSuffix(name, ending) && file != hyprFile {
				read(file, of)
			}
		}
	}
	shell := func(l string) (string, string, bool) {
		found := shellLine.FindStringSubmatch(l)
		if found == nil {
			return "", "", false
		}
		value := plainValue.FindStringSubmatch(found[2])
		if value == nil {
			return "", "", false
		}
		return found[1], value[1] + value[2] + value[3], true
	}
	lua := func(l string) (string, string, bool) {
		found := luaLine.FindStringSubmatch(l)
		if found == nil {
			return "", "", false
		}
		return found[1], found[2] + found[3], true
	}
	all(".config/environment.d", ".conf", shell)
	read(".config/uwsm/env", shell)
	read(".config/uwsm/default", shell)
	all(".config/uwsm/env.d", "", shell)
	read(".config/uwsm/env-hyprland", shell)
	all(".config/uwsm/env-hyprland.d", "", shell)
	all(".config/hypr", ".lua", lua)
	return func(name, value string) string {
		for _, l := range slices.Backward(lines) {
			if l.name == name && l.value == value {
				return l.file
			}
		}
		return ""
	}
}

// SecretWithin and SecretLast are in the names of variables, or end them, whose value is never shown: a window can be
// seen, shared and photographed. The window hides what is typed for one of them.
var (
	SecretWithin = []string{
		"token", "secret", "passw", "passphrase", "apikey", "api_key", "accesskey", "access_key", "credential", "private",
	}
	SecretLast = []string{"_key", "_pass", "_pwd", "_pat", "_auth"}
)

// secretValue is an address with a password in it, as databases and proxies have.
var secretValue = regexp.MustCompile(`://[^/\s:@]*:[^/\s@]+@`)

func isSecret(name, value string) bool {
	name = strings.ToLower(name)
	named := slices.ContainsFunc(SecretWithin, func(part string) bool { return strings.Contains(name, part) }) ||
		slices.ContainsFunc(SecretLast, func(end string) bool { return strings.HasSuffix(name, end) })
	return value != "" && (named || secretValue.MatchString(value))
}
