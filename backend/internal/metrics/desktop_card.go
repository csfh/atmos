package metrics

import (
	"errors"
	"fmt"
	"path/filepath"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "graphics.desktop_card", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: desktopCards, Read: desktopCard, Write: setDesktopCard,
	})
}

// cardLinks are the names that udev gives the cards, by the card. One with a colon is of no use, as that stands between two.
func cardLinks(h *Host) map[string]string {
	out := map[string]string{}
	names, _ := h.List("/dev/dri")
	for _, name := range names {
		at, err := filepath.EvalSymlinks(h.Path("/dev/dri/" + name))
		if node := filepath.Base(at); err == nil && node != name && strings.HasPrefix(node, "card") && !strings.Contains(name, ":") {
			if _, had := out[node]; !had || strings.HasPrefix(name, "atmos-") {
				out[node] = "/dev/dri/" + name
			}
		}
	}
	return out
}

// errOneCard is that there is nothing to choose.
var errOneCard = Absent("only one graphics card")

func desktopCards(h *Host) ([]Option, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	if len(all) < 2 {
		return nil, errOneCard
	}
	out := options(automatic, "Automatic")
	if now, err := desktopCard(h); err == nil && now != automatic && !h.Exists(h.Home(desktopFile)) {
		out = nil // a file of the user's says which, and goes on to do so
	}
	for _, c := range all {
		out = append(out, Option{Value: c.address(h), Label: c.name})
	}
	return out, nil
}

// desktopCard is the first of the list that the desktop is started with.
func desktopCard(h *Host) (string, error) {
	all, err := cards(h)
	if err != nil {
		return "", err
	}
	if len(all) < 2 {
		return "", errOneCard
	}
	var list string
	folder := h.Home(filepath.Dir(desktopFile))
	names, _ := h.List(folder)
	slices.Sort(names)
	for _, name := range names {
		text, _ := h.Text(folder + "/" + name)
		for l := range strings.Lines(text) {
			if m := shellLine.FindStringSubmatch(strings.TrimSpace(l)); m != nil && m[1] == drmDevices {
				list = strings.Trim(m[2], `"'`)
			}
		}
	}
	first, _, _ := strings.Cut(list, ":")
	if first == "" {
		return automatic, nil
	}
	at, err := filepath.EvalSymlinks(h.Path(first))
	for _, c := range all {
		if err == nil && c.node() == filepath.Base(at) {
			return c.address(h), nil
		}
	}
	return first, nil
}

// setDesktopCard counts from the next login. The other cards stay in the list: a desktop has to start when the one
// in the dock isn't there.
func setDesktopCard(h *Host, to string) error {
	file := h.Home(desktopFile)
	if to == automatic {
		return h.Edit(file, func(string) (string, error) { return "", nil })
	}
	all, err := cards(h)
	if err != nil {
		return err
	}
	if len(all) < 2 {
		return errOneCard
	}
	first := slices.IndexFunc(all, func(c card) bool { return c.address(h) == to })
	if first < 0 {
		return errors.New("this graphics card is no longer there")
	}
	all = slices.Concat(all[first:first+1], all[:first], all[first+1:])
	links := cardLinks(h)
	var list, rules []string
	for _, c := range all {
		link := links[c.node()]
		if link == "" {
			slot := strings.NewReplacer(":", "-", ".", "-").Replace(c.address(h))
			link = "/dev/dri/atmos-" + slot
			rules = append(rules, fmt.Sprintf(`SUBSYSTEM=="drm", KERNEL=="card[0-9]*", KERNELS=="%s", SYMLINK+="dri/atmos-%s"`, c.address(h), slot))
		}
		list = append(list, link)
	}
	if len(rules) > 0 {
		text, err := h.Text(deviceRules)
		if err != nil {
			return err
		}
		for i, r := range rules {
			text = withRule(text, fmt.Sprintf("graphics.name%d", i), "none", "named", r)
		}
		const andName = ` && udevadm control --reload && udevadm trigger --settle --subsystem-match=drm`
		if err := asRoot(h, writeFile+andName, text, deviceRules); err != nil {
			return err
		}
	}
	return h.Edit(file, func(string) (string, error) {
		return byAtmos + "\n# The card that draws the desktop comes first.\nexport " + drmDevices + "=" + strings.Join(list, ":") + "\n", nil
	})
}

const (
	drmDevices  = "AQ_DRM_DEVICES"
	desktopFile = ".config/uwsm/env.d/90-atmos-graphics.conf"
)
