package metrics

import (
	"errors"
	"fmt"
	"net/url"
	"path"
	"strings"
	"unicode"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// Taking it back at once must wait for it: the icon can take a while.
	Offer(Action{Name: "apps.add_web", Queue: "apps", Takes: []Column{TextColumn("name"), TextColumn("address")}, Changes: addsApp, Run: addWebApp})
}

// addsApp is taken back by uninstalling the app. That can't be another one: a name that is taken is refused.
func addsApp(_ *Host, a Args) (Effect, error) {
	return Effect{Of: a.Text("name"), Undo: Back("apps.uninstall", Args{"id": a.Text("name")})}, nil
}

// addWebApp has Omarchy make a launcher that opens a website in a window of its own.
func addWebApp(h *Host, a Args) (string, error) {
	name := a.Text("name")
	if err := unusedAppName(h, name); err != nil {
		return "", About("name", err)
	}
	address, err := webAddress(a.Text("address"))
	if err != nil {
		return "", About("address", err)
	}
	// Without an icon it looks for that of the website, and gives up if it gets none.
	err = slowly(h, "omarchy-webapp-install", name, address, "")
	if err != nil && strings.Contains(err.Error(), noWebIcon) {
		return "Its icon couldn't be fetched from the website.", h.Run("omarchy-webapp-install", name, address, "applications-internet")
	}
	return "", err
}

const noWebIcon = "Failed to download icon"

// unusedAppName is whether a new app can have this name. Omarchy would write over one that has it.
func unusedAppName(h *Host, name string) error {
	if err := newAppName(name); err != nil {
		return err
	}
	all, err := installedApps(h)
	if err != nil {
		return err
	}
	for _, app := range all {
		if of, _ := app["name"].(string); strings.EqualFold(of, name) {
			return fmt.Errorf("there is already an app called %s", of)
		}
	}
	// One that isn't listed, as it is hidden or its program is gone, has its file all the same.
	for _, folder := range appFolders(h) {
		if h.Exists(path.Join(folder.path, name+".desktop")) {
			return fmt.Errorf("there is already an app called %s", name)
		}
	}
	return nil
}

// newAppName is whether an app can have this name, which is that of its file as well.
func newAppName(name string) error {
	if desktopID(name) == nil {
		return nil
	}
	for i, r := range name {
		if desktopID("x"+string(r)) == nil {
			if i == 0 && desktopID(string(r)) != nil {
				return errors.New("the name has to start with a letter or digit")
			}
			continue
		}
		if !unicode.IsPrint(r) {
			break
		}
		return fmt.Errorf("the name can't contain %c", r)
	}
	return errors.New("this can't be the name of an app")
}

// webAddress is an address as somebody types it, with what a browser would add.
func webAddress(typed string) (string, error) {
	bad := errors.New("the website address has to look like example.com")
	address := strings.TrimSpace(typed)
	if !strings.Contains(address, "://") {
		scheme := "https://"
		// What somebody works on themselves has no certificate.
		if u, err := url.Parse("http://" + address); err == nil && (u.Hostname() == "localhost" || strings.HasPrefix(u.Hostname(), "127.")) {
			scheme = "http://"
		}
		address = scheme + address
	}
	u, err := url.Parse(address)
	switch {
	case err != nil || strings.ContainsFunc(address, func(r rune) bool { return unicode.IsSpace(r) || unicode.IsControl(r) }):
		return "", bad
	case !strings.EqualFold(u.Scheme, "http") && !strings.EqualFold(u.Scheme, "https"):
		return "", errors.New("the website address has to start with https:// or http://")
	case u.User != nil || u.Hostname() == "" || strings.HasPrefix(u.Hostname(), "-"):
		return "", bad
	}
	return address, nil
}
