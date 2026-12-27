package metrics

import (
	"errors"
	"fmt"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "software.packages", On: Every(time.Minute), Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("version"), TextColumn("about"), NumberColumn("size", Bytes), TextColumn("source")},
		Read:    packages, Within: 20 * time.Second, Follows: packageFolder,
	})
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
	Offer(Action{Name: "software.add", Run: func(h *Host, _ Args) (string, error) {
		return "Choose a package in the terminal window that opens.", inTerminal(h, "omarchy-pkg-install")
	}})
	Offer(Action{Name: "software.remove", Takes: []Column{TextColumn("name")}, Run: func(h *Host, a Args) (string, error) {
		if !packageName.MatchString(a.Text("name")) {
			return "", fmt.Errorf("%q is not the name of a package", a.Text("name"))
		}
		return "Confirm in the terminal window that opens.", inTerminal(h, "sudo pacman -Rns "+a.Text("name"))
	}})
}

var (
	packageName = regexp.MustCompile(`^[a-z0-9@_+][a-z0-9@._+-]*$`)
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
		if slices.Contains(elsewhere, row.Text("name")) {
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

const lookedFor = 10 * time.Minute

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

// packageAbout is what an installed package says it is, or "" if that can't be told.
func packageAbout(h *Host, name, version string) string {
	text, _ := h.Text(packageFolder + "/" + name + "-" + version + "/desc")
	_, after, _ := strings.Cut("\n"+text, "\n%DESC%\n")
	about, _, _ := strings.Cut(after, "\n")
	return strings.TrimSpace(about)
}

// packageVersion is the version that a package has from its makers, without what the distribution adds: 26.3.1
// of `mesa-1:26.3.1-3`. It is "" for one that isn't installed.
func packageVersion(h *Host, name string) string {
	installed, _ := h.List(packageFolder)
	for _, folder := range installed {
		// Neither mesa-utils nor lib32-mesa.
		rest, ok := strings.CutPrefix(folder, name+"-")
		if !ok || strings.Count(rest, "-") != 1 || !strings.ContainsAny(rest[:1], "0123456789") {
			continue
		}
		version, _, _ := strings.Cut(rest, "-")
		if _, own, ok := strings.Cut(version, ":"); ok {
			version = own
		}
		return version
	}
	return ""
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
