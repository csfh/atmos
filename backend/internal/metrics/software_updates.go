package metrics

import (
	"errors"
	"fmt"
	"os"
	"slices"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// checkupdates downloads the package lists, so rarely, and when packages have changed.
	Register(Table{
		Name: "software.updates", On: Every(time.Hour), Key: "name",
		Columns: []Column{
			TextColumn("name"), TextColumn("version"), TextColumn("available"),
			FlagColumn("restart").Optional(), TextColumn("about").Optional(),
		},
		Read: func(h *Host) ([]Row, error) { return updates(h, false) }, Within: 45 * time.Second, Follows: packageFolder,
	})
	// All that is watched is read again after an action, so the list shows what this found.
	Offer(Action{Name: "software.check_updates", Run: func(h *Host, _ Args) (string, error) {
		found, err := updates(h.Fresh(), true)
		if err != nil {
			return "", err
		}
		return updatable(len(found)), nil
	}})
}

// notLooked says why there is no telling whether there are updates.
func notLooked(err error) error {
	if said := err.Error(); strings.Contains(said, "Cannot fetch updates") || strings.Contains(said, "did not answer") {
		return errors.New("the package servers did not answer. Check the internet connection")
	}
	return err
}

// updatable says how many packages have a newer version.
func updatable(packages int) string {
	switch packages {
	case 0:
		return "Everything is up to date."
	case 1:
		return "1 package can be updated."
	}
	return fmt.Sprintf("%d packages can be updated.", packages)
}

// A looked keeps what checkupdates printed for a while. Every visit to the page, and every action there, reads
// the list again, and each time it would download the package lists.
type looked struct {
	sync.Mutex // Who comes while somebody looks gets what they find.
	out        string
	at         time.Time // as the clock on the wall has it, which goes on while the machine sleeps
	packages   time.Time
	machine    string
}

// get looks if nobody has lately, or again is set. Packages is when the installed ones last changed.
func (l *looked) get(machine string, packages time.Time, again bool, look func() (string, error)) (string, error) {
	l.Lock()
	defer l.Unlock()
	age := time.Now().Round(0).Sub(l.at)
	if !again && age >= 0 && age < lookedFor && machine == l.machine && packages.Equal(l.packages) {
		return l.out, nil
	}
	out, err := look()
	if err != nil {
		l.at = time.Time{}
		return "", err
	}
	l.out, l.at, l.packages, l.machine = out, time.Now().Round(0), packages, machine
	return out, nil
}

const lookedFor = 10 * time.Minute

var lastLooked looked

// It ends with 2 when there is nothing. Where it usually keeps the package lists, only one can look at a
// time, and Omarchy's bar looks as well. In this folder the daily reminder does, and they take turns.
const lookForUpdates = `d="$HOME/.cache/atmos/updates"; mkdir -p "$d"; CHECKUPDATES_DB="$d" flock -o "$d" checkupdates --nocolor; [ $? -ne 1 ]`

func updates(h *Host, again bool) ([]Row, error) {
	look := func() (string, error) { return h.Slow(40*time.Second, "sh", "-c", lookForUpdates) }
	var changed time.Time
	if info, err := os.Stat(h.Path(packageFolder)); err == nil {
		changed = info.ModTime()
	}
	out, err := lastLooked.get(h.Path("/"), changed, again, look)
	if err != nil {
		return nil, notLooked(err)
	}
	rows := listed(out, restarters(h))
	for _, row := range rows {
		if about := packageAbout(h, row.Text("name"), row.Text("version")); about != "" {
			row["about"] = about
		}
	}
	return rows, nil
}

// listed reads what checkupdates prints. Those of `restarts` take effect after a restart.
func listed(out string, restarts []string) []Row {
	var rows []Row
	for l := range strings.Lines(out) {
		if f := strings.Fields(l); len(f) == 4 && f[2] == "->" {
			row := Row{"name": f[0], "version": f[1], "available": f[3]}
			if slices.Contains(restarts, f[0]) {
				row["restart"] = true
			}
			rows = append(rows, row)
		}
	}
	return rows
}
