package metrics

import (
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	for name, user := range map[string]bool{"services.system": false, "services.user": true} {
		Register(Table{
			Name: name, On: Every(5 * time.Second), Key: "name",
			Columns: []Column{
				TextColumn("name"), TextColumn("title"), TextColumn("about"), TextColumn("state"), FlagColumn("running"), FlagColumn("failed"), FlagColumn("at_start"), FlagColumn("can_enable"),
				// What else happens then, where that is more than anybody would think.
				TextColumn("stopping").Optional(), TextColumn("starting").Optional(), TextColumn("disabling").Optional(),
			},
			Read: func(h *Host) ([]Row, error) { return services(h, user) },
		})
	}
}

var (
	onBus   = regexp.MustCompile(`^dbus-:[^-]*-(.+)@[^@]*$`)
	escaped = regexp.MustCompile(`\\x[2-7][0-9a-f]`)
)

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
	files, err := servicesInstalled[user].files(h.Now, func() ([]string, error) {
		which := []string{"show", "--property=UnitPath", "--value"}
		if user {
			which = append([]string{"--user"}, which...)
		}
		said, err := h.Command("systemctl", which...)
		return strings.Fields(said), err
	}, func() (files []unitFile, err error) {
		err = ask(&files, "list-unit-files", "--type=service")
		return files, err
	})
	if err != nil {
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
		row := Row{
			"name": name, "title": serviceTitle(name), "about": serviceAbout(name, about), "state": state, "running": running, "failed": failed,
			"at_start":   strings.HasPrefix(starts[name], "enabled"),
			"can_enable": slices.Contains([]string{"enabled", "disabled", "enabled-runtime"}, starts[name]),
		}
		say(row, "stopping", stopping(user, name))
		say(row, "starting", starting(user, name))
		say(row, "disabling", disabling(user, name))
		rows = append(rows, row)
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
