package metrics

import (
	"fmt"
	"path"
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "apps.uninstall", Queue: "apps", Takes: []Column{TextColumn("id")}, Run: uninstall})
}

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
