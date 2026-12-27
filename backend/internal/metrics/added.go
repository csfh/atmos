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

// addable is what a user can download from an address beside what comes with Omarchy.
type addable struct {
	one, many string // as in messages
	// folder has those of the user, and shipped those of Omarchy.
	folder, shipped string
	command         string // Omarchy's commands for it begin with this
	suffix          string // an address may end in it, which is no part of the name
	reserved        string // no name for one
	now             func(*Host) (string, error)
}

const ownThemes = ".config/omarchy/themes/"

var (
	addedThemes = addable{
		one: "theme", many: "themes", folder: ownThemes, shipped: "themes", command: "omarchy-theme", suffix: "-theme",
		now: func(h *Host) (string, error) { return stateLine(h, "current/theme.name") },
	}
	addedIcons = addable{
		one: "icon set", many: "icon sets", folder: iconSetsFolder, shipped: "icons", command: "omarchy-icons", suffix: "-icons", reserved: "original",
		now: func(h *Host) (string, error) {
			name, err := line(h, "omarchy-icons-current")
			return setFolder(name), err
		},
	}
)

func init() {
	addedThemes.offer("appearance.add_theme", "appearance.update_themes", "appearance.remove_theme", "slug", func(slug string) string { return slug })
	Offer(Action{Name: "appearance.browse_themes", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Launch("xdg-open", "https://omarchy.org/themes/")
	}})
	addedIcons.offer("appearance.add_icon_set", "appearance.update_icon_sets", "appearance.remove_icon_set", "name", setFolder)
}

// offer has an action for each of the three. The last takes a name in this column, which slug makes that of its folder.
func (a addable) offer(add, update, remove, column string, slug func(string) string) {
	Offer(Action{Name: add, Queue: a.many, Takes: []Column{TextColumn("address")}, Run: func(h *Host, given Args) (string, error) {
		address, name, err := a.at(given.Text("address"))
		if err != nil {
			return "", About("address", err)
		}
		// Omarchy would delete it first, and it may be one that the user works on.
		for _, dir := range []string{h.Home(a.folder), omarchyShare + a.shipped} {
			if _, err := os.Lstat(h.Path(path.Join(dir, name))); err == nil {
				return "", About("address", fmt.Errorf("the %s %s is installed already", a.one, titled(name)))
			}
		}
		return fmt.Sprintf("The %s is downloaded in a terminal window.", a.one), inTerminal(h, a.command+"-install "+address)
	}})
	Offer(Action{Name: update, Queue: a.many, Run: func(h *Host, _ Args) (string, error) {
		if _, err := h.Command(a.command + "-extras"); Refused(err) { // which is how it says that there are none
			return "", fmt.Errorf("no %s was added by its address", a.one)
		} else if err != nil {
			return "", err
		}
		return fmt.Sprintf("The %s are updated in a terminal window.", a.many), inTerminal(h, a.command+"-update")
	}})
	Offer(Action{
		Name: remove, Queue: a.many, Takes: []Column{TextColumn(column)},
		Changes: func(h *Host, given Args) (Effect, error) {
			return Effect{Of: titled(given.Text(column)), Undo: restored(h.Home(a.folder + slug(given.Text(column))))}, nil
		},
		Run: func(h *Host, given Args) (string, error) { return "", a.remove(h, slug(given.Text(column))) },
	})
}

// has is whether one has its folder among those that the user added. One that is only linked there is worked
// on elsewhere.
func (a addable) has(h *Host, slug string) bool {
	if slug == "" || slug != path.Base(slug) || strings.HasPrefix(slug, ".") {
		return false
	}
	is, err := os.Lstat(h.Path(h.Home(a.folder + slug)))
	return err == nil && is.IsDir()
}

// remove puts one in the trash. Omarchy's own command deletes it for good.
func (a addable) remove(h *Host, slug string) error {
	if !a.has(h, slug) {
		return fmt.Errorf("only %s that you have added can be removed", a.many)
	}
	now, err := a.now(h)
	if err != nil {
		return err
	}
	if now == slug {
		return fmt.Errorf("this %s is in use", a.one)
	}
	return throwAway(h, h.Home(a.folder+slug))
}

// What these allow means nothing to a shell, and is no option.
var (
	gitAddress = regexp.MustCompile(`^(https?://|ssh://|git@)[\w.@:/~+-]+$`)
	addedName  = regexp.MustCompile(`^[a-z0-9_][a-z0-9._+-]*$`)
)

// at is an address as Git takes it, and the name that Omarchy gives what is there.
func (a addable) at(typed string) (address, name string, err error) {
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
	name = strings.ToLower(strings.TrimSuffix(strings.TrimPrefix(name, "omarchy-"), a.suffix))
	if !gitAddress.MatchString(address) || !inside || !strings.Contains(host, ".") || strings.HasPrefix(host, "-") ||
		!addedName.MatchString(name) || name == a.reserved {
		return "", "", errors.New("the address has to look like github.com/name/" + strings.TrimPrefix(a.suffix, "-"))
	}
	return address, name, nil
}
