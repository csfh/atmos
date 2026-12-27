package metrics

import (
	"cmp"
	"errors"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const iconSetsFolder = ".config/omarchy/icons/"

func init() {
	Register(Table{
		Name: "appearance.icon_sets", On: Files(5*time.Second, currentTheme+"colors.toml", iconSetsFolder), Key: "name",
		Columns: []Column{TextColumn("name"), ListColumn("examples"), FlagColumn("own")},
		Read:    iconSets, Within: previewing + previewWithin,
	})
	Register(Choice{
		Name: "appearance.icons", On: iconFiles, Keep: NoHistory,
		Find:  func(h *Host) ([]Option, error) { return optionLines(h, "omarchy-icons-list") },
		Read:  func(h *Host) (string, error) { return line(h, "omarchy-icons-current") },
		Write: func(h *Host, icons string) error { return slowly(h, "omarchy-icons-set", icons) },
	})
}

// examples are apps that people know by their icons. Of each of these kinds the first shows that is here.
var examples = [][]string{
	{"google-chrome", "chromium", "firefox", "brave-desktop", "zen-browser"},
	{"foot", "com.mitchellh.ghostty", "Alacritty", "kitty"},
	{"folio", "obsidian", "libreoffice-writer"},
	{"omarchy-spotify", "spotify-client", "mpv"},
	{"steam", "docker", "signal-desktop", "kdenlive", "omacalc"},
}

// iconSets lists the sets of app icons, each with small pictures of a few, in the colors of the theme.
func iconSets(h *Host) ([]Row, error) {
	sets, err := optionLines(h, "omarchy-icons-list")
	if err != nil {
		return nil, err
	}
	colors, err := h.Text(h.Home(currentTheme + "colors.toml"))
	if err != nil {
		return nil, err
	}
	// What an app brings itself, which is also what it keeps where a set leaves it out. Omarchy draws the
	// current set into the folder of the user.
	brought := newIcons(h, systemIcons...)
	var apps []string
	for _, kind := range examples {
		for _, app := range kind {
			if brought.of(app) != "" {
				apps = append(apps, app)
				break
			}
		}
	}
	var rows []Row
	for _, set := range sets {
		drawn := drawnBySet(h, set.Value, apps, colors)
		pictures := []string{}
		for _, app := range apps {
			pictures = append(pictures, cmp.Or(drawn[app], brought.of(app)))
		}
		rows = append(rows, Row{"name": set.Value, "examples": pictures, "own": addedIcons.has(h, setFolder(set.Value))})
	}
	return rows, nil
}

// setFolder is the name of the folder of a set, which Omarchy lists by a nicer one.
func setFolder(set string) string {
	return strings.ReplaceAll(strings.ToLower(set), " ", "-")
}

// drawnBySet has a small picture for each of the apps that a set has an icon for.
func drawnBySet(h *Host, set string, apps []string, colors string) map[string]string {
	drawn, templates := map[string]string{}, map[string]string{}
	in := newPreviewer(h)
	for _, app := range apps {
		switch file := inSet(h, set, app); path.Ext(file) {
		case ".svg":
			drawn[app] = in.of(file)
		case ".tpl":
			small, err := previewOf(h, file, colors)
			if err == nil {
				drawn[app] = small
			} else if errors.Is(err, fs.ErrNotExist) && small != "" {
				templates[app] = file
			}
		}
	}
	if len(templates) == 0 {
		return drawn
	}
	// Without them an app shows what it brings.
	_ = drawTemplates(h, templates, func(app, picture string) {
		small, _ := previewOf(h, templates[app], colors)
		if small != "" && makePreview(h, templates[app], picture, small) == nil {
			drawn[app] = small
		}
	})
	return drawn
}

// inSet is the file that a set has for an app, or "". As in Omarchy one of the user goes before that of a set of
// the same name that Omarchy brings, and a link in a set that was cloned doesn't count: it may point anywhere.
func inSet(h *Host, set, app string) string {
	folder := setFolder(set)
	for _, sets := range []string{h.Home(iconSetsFolder), omarchyShare + "icons"} {
		for _, kind := range []string{".svg.tpl", ".svg"} {
			file := path.Join(sets, folder, app+kind)
			about, err := os.Lstat(h.Path(file))
			if err != nil || about.Mode()&fs.ModeSymlink != 0 && h.Exists(path.Join(sets, folder, ".git")) {
				continue
			}
			return file
		}
	}
	return ""
}

// drawTemplates has Omarchy draw icons in the colors of the theme, in a folder of their own that goes afterwards,
// and hands on each picture.
func drawTemplates(h *Host, templates map[string]string, made func(app, picture string)) error {
	folder, err := os.MkdirTemp("", "atmos-icons-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(folder)
	in, out := filepath.Join(folder, "in"), filepath.Join(folder, "out")
	if err := errors.Join(os.Mkdir(in, 0o700), os.Mkdir(out, 0o700)); err != nil {
		return err
	}
	for app, file := range templates {
		text, err := h.File(file)
		if err != nil {
			return err
		}
		if err := os.WriteFile(filepath.Join(in, app+".svg.tpl"), text, 0o600); err != nil {
			return err
		}
	}
	if _, err := h.Slow(previewWithin, "omarchy-theme-set-templates", "--icons", h.Home(currentTheme), out, in); err != nil {
		return err
	}
	for app := range templates {
		made(app, filepath.Join(out, app+".svg"))
	}
	return nil
}
