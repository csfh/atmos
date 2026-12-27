package metrics

import (
	"errors"
	"fmt"
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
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
