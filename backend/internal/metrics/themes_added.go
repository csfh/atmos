package metrics

import (
	"errors"
	"fmt"
	"os"
	"path"
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// ownThemes has the themes that don't come with Omarchy.
const ownThemes = ".config/omarchy/themes/"

func init() {
	Offer(Action{Name: "appearance.add_theme", Queue: "themes", Takes: []Column{TextColumn("address")}, Run: func(h *Host, a Args) (string, error) {
		address, name, err := themeAt(a.Text("address"))
		if err != nil {
			return "", err
		}
		// Omarchy would delete it first, and it may be one that the user works on.
		for _, dir := range []string{h.Home(ownThemes), omarchyShare + "themes"} {
			if _, err := os.Lstat(h.Path(path.Join(dir, name))); err == nil {
				return "", fmt.Errorf("a theme called %s is installed already", titled(name))
			}
		}
		return "The theme is downloaded in a terminal window.", inTerminal(h, "omarchy-theme-install "+address)
	}})
	Offer(Action{Name: "appearance.update_themes", Queue: "themes", Run: func(h *Host, _ Args) (string, error) {
		if _, err := h.Command("omarchy-theme-extras"); err != nil {
			return "", errors.New("no theme was added by its address")
		}
		return "The themes are updated in a terminal window.", inTerminal(h, "omarchy-theme-update")
	}})
	Offer(Action{
		Name: "appearance.remove_theme", Queue: "themes", Takes: []Column{TextColumn("slug")},
		Logs: func(_ *Host, a Args) string { return titled(a.Text("slug")) },
		Run:  func(h *Host, a Args) (string, error) { return "", removeTheme(h, a.Text("slug")) },
	})
}

// ownTheme is whether a theme has its folder among those that the user added. One that is only linked there
// is worked on elsewhere.
func ownTheme(h *Host, slug string) bool {
	if slug == "" || slug != path.Base(slug) || strings.HasPrefix(slug, ".") {
		return false
	}
	is, err := os.Lstat(h.Path(h.Home(ownThemes + slug)))
	return err == nil && is.IsDir()
}

// removeTheme puts one in the trash. Omarchy's own command deletes it for good.
func removeTheme(h *Host, slug string) error {
	if !ownTheme(h, slug) {
		return errors.New("only a theme that you have added can be removed")
	}
	now, err := stateLine(h, "current/theme.name")
	if err != nil {
		return err
	}
	if now == slug {
		return errors.New("this theme is in use")
	}
	return slowly(h, "gio", "trash", h.Home(ownThemes+slug))
}

// What these allow means nothing to a shell, and is no option.
var (
	gitAddress = regexp.MustCompile(`^(https?://|ssh://|git@)[\w.@:/~+-]+$`)
	themeName  = regexp.MustCompile(`^[a-z0-9_][a-z0-9._+-]*$`)
)

// themeAt is the address of a theme as Git takes it, and the name that Omarchy gives the theme there.
func themeAt(typed string) (address, name string, err error) {
	address = strings.TrimSuffix(strings.TrimSpace(typed), "/")
	if !strings.Contains(address, "://") && !strings.HasPrefix(address, "git@") {
		address = "https://" + address
	}
	_, rest, _ := strings.Cut(address, "://")
	if after, ok := strings.CutPrefix(address, "git@"); ok {
		rest = strings.Replace(after, ":", "/", 1)
	}
	host, _, inside := strings.Cut(rest, "/")
	name = strings.TrimSuffix(path.Base(rest), ".git")
	name = strings.ToLower(strings.TrimSuffix(strings.TrimPrefix(name, "omarchy-"), "-theme"))
	if !gitAddress.MatchString(address) || !inside || !strings.Contains(host, ".") || strings.HasPrefix(host, "-") || !themeName.MatchString(name) {
		return "", "", errors.New("the address has to look like github.com/name/theme")
	}
	return address, name, nil
}
