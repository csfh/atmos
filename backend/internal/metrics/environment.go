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
		Columns: []Column{TextColumn("name"), TextColumn("value"), FlagColumn("mine"), FlagColumn("secret")},
		Read:    environment,
	})
	Offer(Action{Name: "environment.set", Takes: []Column{TextColumn("name"), TextColumn("value")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		return "Applies to programs you open from now on.", setEnvironment(h, a.Text("name"), a.Text("value"))
	}})
	Offer(Action{Name: "environment.remove", Takes: []Column{TextColumn("name")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		if hyprLine(h, "env."+a.Text("name")) == "" {
			return "", errors.New("this variable wasn't set in Atmos")
		}
		return "The variable is removed the next time you log in.", configure(h, "env."+a.Text("name"), "", func(*Host) bool { return true })
	}})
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
		return errors.New("a name can only contain letters, digits, and underscores")
	case slices.Contains(untouchable, name):
		return fmt.Errorf("%s can't be changed here, because a wrong value could keep the desktop from starting", name)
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
			rows = append(rows, Row{"name": name, "value": value, "mine": true, "secret": isSecret(name, value)})
		}
	}
	for _, l := range h.Environment() {
		name, value, _ := strings.Cut(l, "=")
		if mine[name] || name == "LC_ALL" {
			continue
		}
		hidden := isSecret(name, value)
		if hidden {
			value = "" // Nothing here needs it.
		}
		rows = append(rows, Row{"name": name, "value": value, "mine": false, "secret": hidden})
	}
	sortRows(rows, "name")
	return rows, nil
}

// Whose value is never shown: a window can be seen, shared and photographed.
var (
	secretName = regexp.MustCompile(`(?i)(token|secret|passw|passphrase|api_?key|access_?key|credential|private|_(key|pass|pwd|pat|auth)$)`)
	// An address with a password in it, as databases and proxies have.
	secretValue = regexp.MustCompile(`://[^/\s:@]*:[^/\s@]+@`)
)

func isSecret(name, value string) bool {
	return value != "" && (secretName.MatchString(name) || secretValue.MatchString(value))
}
