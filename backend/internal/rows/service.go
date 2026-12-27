package rows

import (
	"cmp"
	"fmt"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// served are the actions that can be done to a service, each of which tells of the service in its row.
var served = []string{"services.start", "services.stop", "services.restart", "services.enable", "services.disable", "services.log"}

// serviceOn is what tells a service apart from the same one of the other kind: the user's own ones end in "of the user".
func serviceOn(name string, user bool) []string {
	if user {
		return []string{name, "of the user"}
	}
	return []string{name}
}

// service is the row of a service of systemd, with what can be done to it, and what starts it.
func service(user bool, r metric.Row) view.Entry {
	name, title, state := r.Text("name"), r.Text("title"), r.Text("state")
	running, failed := r.Flag("running"), r.Flag("failed")
	about := tellingFirst(described(strings.TrimSuffix(name, ".service"), r.Text("about")))
	entry := view.Entry{Key: name, Title: title, Detail: about, Value: doing(state), Alert: failed}
	// Some are there twice, once for the machine and once for the user, and end something else.
	which := "the system service"
	if user {
		which = "your service"
	}
	asks := func(verb string) string { return fmt.Sprintf("%s %s %s?", verb, which, title) }
	if !user {
		entry.Apart = "system service"
	}
	// Atmos doesn't stop what it depends on.
	if user && name == "atmosd.service" {
		return entry
	}
	call := func(action string) view.Call {
		return view.Run(action, view.Args{"name": name, "user": user}, serviceOn(name, user)...)
	}
	for _, action := range served {
		entry.Tells = append(entry.Tells, call(action).Key)
	}
	stopping := r.Text("stopping")
	stop := func() view.Button {
		b := confirmed("Stop", cmp.Or(stopping, "Anything that depends on this service stops working until it is started again."), call("services.stop"))
		b.Asks.Title = asks("Stop")
		return b
	}
	restart := func() view.Button {
		if stopping == "" {
			return press("Restart", call("services.restart"))
		}
		b := confirmed("Restart", stopping, call("services.restart"))
		b.Asks.Title = asks("Restart")
		return b
	}
	// It ends each time it is started, so there is only an end to that.
	looping := state == "auto-restart"
	// Its work is done, and what is left of it is for the end: starting it again does that first.
	finished := running && state == "exited"
	if finished {
		const first = "Anything this service normally does at shutdown happens now"
		stopped := confirmed("Stop", cmp.Or(stopping, first+"."), call("services.stop"))
		stopped.Asks.Title = asks("Stop")
		entry.Asides = append(entry.Asides, stopped)
		again := confirmed("Run again", cmp.Or(stopping, first+". Then it starts again."), call("services.restart"))
		again.Asks.Title = fmt.Sprintf("Run %s %s again?", which, title)
		entry.Buttons = append(entry.Buttons, again)
	}
	if failed || looping {
		entry.Buttons = append(entry.Buttons, Mends(user, name, title, r.Text("starting"))[0])
	}
	switch {
	case finished:
	case looping:
		entry.Buttons = append(entry.Buttons, stop())
	case running:
		entry.Buttons = append(entry.Buttons, restart(), stop())
	default:
		entry.Buttons = append(entry.Buttons, Mends(user, name, title, r.Text("starting"))[1])
	}
	if !r.Flag("can_enable") {
		return entry
	}
	entry.Switch = serviceSwitch(user, r, call)
	return entry
}

// serviceSwitch is whether a service starts with the desktop or the machine, which is asked about where it is turned
// off by something else.
func serviceSwitch(user bool, r metric.Row, call func(string) view.Call) *view.Switch {
	// As for the apps, and apart from "Start", which is for now.
	what := "Starts at boot"
	if user {
		what = "Starts at login"
	}
	sw := flips(what, r.Flag("at_start"), func(on bool) view.Call {
		if on {
			return call("services.enable")
		}
		return call("services.disable")
	})
	// This is asked also where the row still says that it is off: the switch may just have been turned on.
	if disabling := r.Text("disabling"); disabling != "" {
		off := confirmed("Turn off", disabling, call("services.disable"))
		off.Asks.Title = fmt.Sprintf("Turn off “%s” for %s?", what, r.Text("title"))
		sw.Asks = off.Asks
	}
	return sw
}

// doing is what a service is doing, for which systemd has words of its own.
func doing(state string) string {
	switch {
	case state == "dead":
		return "Not running"
	// It had one thing to do, and did it.
	case state == "exited":
		return "Finished"
	case state == "auto-restart":
		return "Restarting"
	case strings.HasPrefix(state, "start"):
		return "Starting"
	case strings.HasPrefix(state, "stop"):
		return "Stopping"
	}
	return words.Titled(state)
}

// tellingFirst is a description of a service in two halves, with the half that tells it from others in front:
// "Disk device monitor · Virtual filesystem service" for "Virtual filesystem service - disk device monitor".
func tellingFirst(about string) view.Detail {
	kind, own, found := strings.Cut(about, " - ")
	if own = strings.TrimSpace(own); found && own != "" {
		return view.Details(words.Raised(own), strings.TrimSpace(kind))
	}
	return view.Details(about)
}
