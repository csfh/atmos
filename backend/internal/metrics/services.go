package metrics

import (
	"errors"
	"fmt"
	"hash/fnv"
	"io/fs"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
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
	for _, v := range []serviceVerb{
		{name: "start", back: "stop", column: "running", to: true},
		{name: "stop", back: "start", column: "running"},
		{name: "restart"},
		{name: "enable", back: "disable", column: "at_start", to: true},
		{name: "disable", back: "enable", column: "at_start"},
	} {
		action := Action{Name: "services." + v.name, Takes: []Column{TextColumn("name"), FlagColumn("user")}, Run: v.run}
		if v.back != "" {
			action.Changes = v.changes
		}
		if v.column == "at_start" { // a switch may be flipped back before it is done
			action.Queue = "services.at_start"
		}
		Offer(action)
	}
	// What a service said last is mostly why it failed.
	Offer(Action{Name: "services.log", Takes: []Column{TextColumn("name"), FlagColumn("user")}, Run: func(h *Host, a Args) (string, error) {
		name, err := unitGiven(a)
		if err != nil {
			return "", err
		}
		// The shell would take the \x2d of a name apart. It can't have a quote.
		return "", inTerminal(h, "journalctl "+either(a.Flag("user"), "--user", "--system")+" --pager-end --unit '"+name+"'")
	}})
}

// unitGiven is the service that an action is about.
func unitGiven(a Args) (string, error) {
	if name := a.Text("name"); unitName.MatchString(name) {
		return name, nil
	}
	return "", fmt.Errorf("%q is not the name of a service", a.Text("name"))
}

// serviceVerb is what systemctl can do with a service. back is the verb that undoes it, and column the one of the
// table that is another way after it.
type serviceVerb struct {
	name, back, column string
	to                 bool
}

func (v serviceVerb) run(h *Host, a Args) (string, error) {
	name, err := unitGiven(a)
	if err != nil {
		return "", err
	}
	user := a.Flag("user")
	if user && name == "atmosd.service" && (v.name == "stop" || v.name == "restart") {
		return "", errors.New("Atmos needs this service to make changes. Use `atmos service " + v.name + "` in a terminal")
	}
	if user {
		err = h.Run("systemctl", "--user", v.name, name)
	} else {
		err = asking(h, "systemctl", v.name, name)
	}
	if err != nil {
		return "", unserved(v.name, name, err)
	}
	if v.back == "" { // it runs as before, so nothing else would tell
		return "The service restarted.", nil
	}
	return "", nil
}

func (v serviceVerb) changes(h *Host, a Args) (Effect, error) {
	all, _ := services(h, a.Flag("user"))
	if rowOf(all, "name", a.Text("name"))[v.column] == v.to {
		return Effect{}, nil // it is so already
	}
	// One of the same name may run for the machine and for the user. No name has a space or a bracket.
	whose := either(a.Flag("user"), " (user)", " (system)")
	return Effect{
		Of:       a.Text("name") + whose,
		OfCalled: serviceTitle(a.Text("name")) + either(a.Flag("user"), " (your service)", " (system service)"),
		Undo:     Back("services."+v.back, a),
	}, nil
}

var unitName = regexp.MustCompile(`^[\w@][\w@:.\\-]*\.service$`)

// jobFailed is how systemctl says that a service didn't do what it was asked.
var jobFailed = regexp.MustCompile(`^Job for \S+ (?:failed because )?(.+?)\.?$`)

// loginTaken is how systemctl says that another login screen starts with the machine already.
var loginTaken = regexp.MustCompile(`/display-manager\.service' already exists and is a symlink to \S*/([^/\s]+)\.service`)

// unserved is what systemctl said of a service, in words for people. They name it, as they are also
// read where it isn't in sight.
func unserved(verb, name string, err error) error {
	if other := loginTaken.FindStringSubmatch(err.Error()); other != nil {
		return fmt.Errorf("only one login screen can start at boot, which is %s now", other[1])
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
	did := "start" // which is where a restart fails, too
	if verb == "stop" {
		did = "stop"
	}
	return fmt.Errorf("%s did not %s: %s", serviceTitle(name), did, why)
}

// serviceAbout is what a service says about itself besides its name. For some that is all they say, and others begin
// with it: `[limine-snapper-sync.service] automatically synchronizes`.
func serviceAbout(name, about string) string {
	bare := func(text string) string { return strings.TrimSuffix(text, ".service") }
	if bare(about) == bare(name) {
		return ""
	}
	if own, rest, found := strings.Cut(about, "]"); found && bare(strings.TrimPrefix(own, "[")) == bare(name) {
		return strings.TrimLeft(rest, ":- ")
	}
	return about
}

// serviceTitle is the name of a service without what systemd adds to it: `app-print\x2dapplet@autostart.service` is
// `print-applet`, `app-com.mitchellh.ghostty.service` is `com.mitchellh.ghostty`, and with the numbers that it was
// started for, `dbus-:1.39-org.a11y.atspi.Registry@0.service` is `org.a11y.atspi.Registry`.
func serviceTitle(name string) string {
	name = strings.TrimSuffix(name, ".service")
	if on := onBus.FindStringSubmatch(name); on != nil {
		return on[1]
	}
	if app, starts := strings.CutSuffix(name, "@autostart"); starts {
		name = strings.TrimPrefix(app, "app-")
	} else if app, ok := strings.CutPrefix(name, "app-"); ok && strings.Contains(app, ".") {
		// An app's own name for itself has dots, and what else begins so may just be called that.
		name = app
	}
	return unescaped(name)
}

var (
	onBus   = regexp.MustCompile(`^dbus-:[^-]*-(.+)@[^@]*$`)
	escaped = regexp.MustCompile(`\\x[2-7][0-9a-f]`)
)

// unescaped is the name of a unit with the characters that systemd writes in another way.
func unescaped(name string) string {
	return escaped.ReplaceAllStringFunc(name, func(code string) string {
		n, _ := strconv.ParseUint(code[2:], 16, 8)
		return string(rune(n))
	})
}

type unitFile struct {
	UnitFile string `json:"unit_file"`
	State    string
}

// unitFiles is what systemd said of the installed services. It reads every one of them for that, which
// takes it a quarter of a second, so it is only asked again when something in its folders is another.
type unitFiles struct {
	mu    sync.Mutex
	dirs  []string
	stamp string
	asked time.Time
	known []unitFile
}

var servicesInstalled = map[bool]*unitFiles{false: {}, true: {}}

// files are the installed services. Without folders to look at, they are not kept.
func (u *unitFiles) files(now time.Time, folders func() ([]string, error), ask func() ([]unitFile, error)) ([]unitFile, error) {
	u.mu.Lock()
	defer u.mu.Unlock()
	if age := now.Sub(u.asked); len(u.dirs) > 0 && age >= 0 && age < 5*time.Minute && u.stamp == stampOf(u.dirs) {
		return u.known, nil
	}
	u.dirs = nil
	dirs, err := folders()
	if err != nil {
		return nil, err
	}
	// Before it is asked: what changes while systemd is reading is noticed the next time.
	stamp := stampOf(dirs)
	known, err := ask()
	if err != nil {
		return nil, err
	}
	u.dirs, u.stamp, u.asked, u.known = dirs, stamp, now, known
	return known, nil
}

// stampOf is another one when anything in the folders is, or in those in them: a service starts with the
// machine because of a link in multi-user.target.wants.
func stampOf(dirs []string) string {
	sum := fnv.New128a()
	for _, dir := range dirs {
		// With the slash, a folder that is a link is followed.
		_ = filepath.WalkDir(dir+"/", func(path string, e fs.DirEntry, err error) error {
			if err != nil {
				return nil
			}
			about, err := e.Info()
			if err == nil {
				fmt.Fprintln(sum, path, about.Size(), about.ModTime().UnixNano())
			}
			return nil
		})
	}
	return string(sum.Sum(nil))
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
