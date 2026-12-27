package metrics

import (
	"errors"
	"io"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

var pictures = []string{".jpg", ".jpeg", ".png", ".webp", ".gif", ".mp4", ".webm"}

const introSwitch = "omarchy-theme-bg-intro"

var errNoWallpaper = Absent("the current wallpaper is missing")

func init() {
	Register(Choice{
		Name: "appearance.wallpaper", On: Every(polled), Keep: NoHistory,
		Find: wallpapers, Called: pictureName,
		Read:  wallpaper,
		Write: func(h *Host, file string) error { return slowly(h, "omarchy-theme-bg-set", file) },
	})
	// Omarchy plays a video that a wallpaper has of its own, until it stops at the picture.
	Register(Toggle{
		Name: "appearance.wallpaper_intros", On: switchFiles, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if !h.Has(introSwitch) {
				return false, Absent("this version of Omarchy doesn't have this setting")
			}
			return !h.Exists(h.Home(omarchyState + "toggles/background-intros-off")), nil
		},
		Write: func(h *Host, on bool) error {
			return h.Run(introSwitch, either(on, "enable", "disable"))
		},
	})
	Offer(Action{
		Name: "appearance.add_wallpaper", Takes: []Column{TextColumn("file")},
		// Its file stays in the list, for whoever wants it again.
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: pictureName(a.Text("file")), Settings: []string{"appearance.wallpaper"}}, nil
		},
		Run: func(h *Host, a Args) (string, error) { return "", addWallpaper(h, a.Text("file")) },
	})
	Offer(Action{
		Name: "appearance.remove_wallpaper", Takes: []Column{TextColumn("file")},
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: pictureName(a.Text("file")), Undo: restored(a.Text("file"))}, nil
		},
		Run: func(h *Host, a Args) (string, error) { return "", removeWallpaper(h, a.Text("file")) },
	})
	// The same ones to look at.
	Register(Table{
		Name: "appearance.wallpapers", On: Every(polled), Key: "file",
		Columns: []Column{TextColumn("file"), TextColumn("name"), TextColumn("preview"), FlagColumn("own")},
		Read:    wallpaperPreviews, Within: previewing + previewWithin,
	})
}

// wallpaper is the picture in use, by the path that wallpapers gives it.
func wallpaper(h *Host) (string, error) {
	link := h.Path(h.Home(omarchyState + "current/background"))
	target, err := filepath.EvalSymlinks(link)
	if errors.Is(err, fs.ErrNotExist) {
		return "", errNoWallpaper
	}
	if err != nil {
		return "", err
	}
	return "/" + strings.TrimPrefix(strings.TrimPrefix(target, h.Path("/")), "/"), nil
}

// ownWallpapers is the folder of what the user has added to the theme in use.
func ownWallpapers(h *Host) (string, error) {
	theme, err := stateLine(h, "current/theme.name")
	return h.Home(".config/omarchy/backgrounds/" + theme), err
}

// wallpapers lists what comes with the theme, what the user has added to it, and the one in use.
func wallpapers(h *Host) ([]Option, error) {
	own, err := ownWallpapers(h)
	if err != nil {
		return nil, err
	}
	// Another can still be chosen when its file was deleted.
	now, err := wallpaper(h)
	if err != nil && !errors.Is(err, errNoWallpaper) {
		return nil, err
	}
	var options []Option
	for _, dir := range []string{h.Home(currentTheme + "backgrounds"), own} {
		names, err := h.List(dir)
		if err != nil {
			return nil, err
		}
		for _, name := range names {
			if slices.Contains(pictures, strings.ToLower(path.Ext(name))) {
				options = append(options, Option{Value: path.Join(dir, name), Label: pictureName(name)})
			}
		}
	}
	if now != "" && !slices.ContainsFunc(options, func(o Option) bool { return o.Value == now }) {
		options = append(options, Option{Value: now, Label: pictureName(now)})
	}
	return options, nil
}

// addWallpaper copies a picture or a video to the user's own for this theme, and shows it.
func addWallpaper(h *Host, file string) error {
	file, err := chosenWallpaper(h, file)
	if err != nil {
		return About("file", err)
	}
	own, err := ownWallpapers(h)
	if err != nil {
		return err
	}
	// One that is listed already needs no copy.
	if dir := path.Dir(file); dir != own && dir != h.Home(currentTheme+"backgrounds") {
		if file, err = h.CopyInto(own, file); err != nil {
			return err
		}
	}
	return slowly(h, "omarchy-theme-bg-set", file)
}

// chosenWallpaper is the path of a file that can be one.
func chosenWallpaper(h *Host, file string) (string, error) {
	file, err := chosen(h, file)
	if err != nil {
		return "", err
	}
	info, err := os.Stat(h.Path(file))
	if err != nil {
		return "", err
	}
	if !info.Mode().IsRegular() || !slices.Contains(pictures, strings.ToLower(path.Ext(file))) || !showable(h.Path(file)) {
		return "", errors.New("choose a PNG, JPEG, WebP, or GIF picture, or an MP4 or WebM video")
	}
	return file, nil
}

// switching is how long Omarchy may take to show another wallpaper. It lets what moves end first.
var switching = 10 * time.Second

// removeWallpaper puts one that the user has added in the trash. Another is shown first if need be.
func removeWallpaper(h *Host, file string) error {
	own, err := ownWallpapers(h)
	if err != nil {
		return err
	}
	if path.Dir(file) != own || !h.Exists(file) {
		return errors.New("only a wallpaper that you have added can be removed")
	}
	shown := func() bool {
		now, _ := filepath.EvalSymlinks(h.Path(h.Home(omarchyState + "current/background")))
		this, _ := filepath.EvalSymlinks(h.Path(file))
		return now == this
	}
	if shown() {
		now, err := wallpaper(h)
		if err != nil {
			return err
		}
		all, err := wallpapers(h)
		if err != nil {
			return err
		}
		other := slices.IndexFunc(all, func(o Option) bool { return o.Value != file && o.Value != now })
		if other < 0 {
			return errors.New("this is the only wallpaper of this theme")
		}
		if err := slowly(h, "omarchy-theme-bg-set", all[other].Value); err != nil {
			return err
		}
		if !Until(switching, func() bool { return !shown() }) {
			return errors.New("the wallpaper is still in use, so it wasn't removed")
		}
	}
	return throwAway(h, file)
}

// showable is whether a file holds a picture or a video, whatever it is called.
func showable(file string) bool {
	f, err := os.Open(file)
	if err != nil {
		return false
	}
	defer f.Close()
	start := make([]byte, 12)
	n, _ := io.ReadFull(f, start)
	return isPicture(start[:n]) || isVideo(start[:n])
}

var pictureNumber = regexp.MustCompile(`^\d+-`)

// pictureGiven is the name of the one that an action was given.
func pictureGiven(_ *Host, a Args) string { return pictureName(a.Text("file")) }

func pictureName(file string) string {
	name := strings.TrimSuffix(path.Base(file), path.Ext(file))
	return titled(pictureNumber.ReplaceAllString(name, ""))
}
