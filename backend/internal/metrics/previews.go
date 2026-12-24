package metrics

import (
	"crypto/md5"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"path"
	"slices"
	"strings"
	"sync/atomic"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	// previews has a small picture of every wallpaper and every drawn icon that was ever listed, or
	// an empty file for one that has none to give.
	previews = ".cache/atmos/previews/"
	// previewing is how long one reading goes on making them. The next one makes more.
	previewing = 2 * time.Second
	// previewWithin is how long one may take.
	previewWithin = 10 * time.Second
)

// previewer makes previews for one reading, for as long as that may take.
type previewer struct {
	h     *Host
	start time.Time
}

func newPreviewer(h *Host) previewer { return previewer{h, time.Now()} }

// of is a small picture of a file, or "" while there is none.
func (p previewer) of(file string) string {
	small, err := previewOf(p.h, file)
	if errors.Is(err, os.ErrNotExist) && small != "" && !p.h.Pretending() && time.Since(p.start) < previewing {
		err = makePreview(p.h, file, file, small)
		tidyPreviews(p.h.Path(p.h.Home(previews)), p.h.Now)
	}
	if err != nil {
		return ""
	}
	return small
}

// wallpaperPreviews lists the wallpapers with a small picture of each, as far as there is one yet.
func wallpaperPreviews(h *Host) ([]Row, error) {
	all, err := wallpapers(h)
	if err != nil {
		return nil, err
	}
	own, err := ownWallpapers(h)
	if err != nil {
		return nil, err
	}
	var rows []Row
	previews := newPreviewer(h)
	for _, o := range all {
		rows = append(rows, Row{"file": o.Value, "name": o.Label, "preview": previews.of(o.Value), "own": path.Dir(o.Value) == own})
	}
	return rows, nil
}

// previewsOf is what all previews of a file begin with, whatever was in it.
func previewsOf(h *Host, file string) string { return h.Home(previews + sum("%s", file) + "-") }

func sum(format string, of ...any) string {
	id := md5.Sum(fmt.Appendf(nil, format, of...))
	return hex.EncodeToString(id[:])
}

var errNoPreview = errors.New("it has no preview")

// previewOf is where the preview of a file is, or would be: then with os.ErrNotExist. A file that
// changes gets another, and so does one that is drawn in other colors.
func previewOf(h *Host, file string, colors ...string) (string, error) {
	about, err := os.Stat(h.Path(file))
	if err != nil {
		return "", err
	}
	small := previewsOf(h, file) + sum("%d\t%d\t%s", about.Size(), about.ModTime().UnixNano(), colors)
	done, err := os.Stat(h.Path(small))
	switch {
	case err != nil:
		return small, err
	case done.Size() > 0:
		return small, nil
	case h.Now.Sub(done.ModTime()) > 24*time.Hour: // it may only have been a bad moment
		return small, os.ErrNotExist
	}
	return "", errNoPreview
}

// making numbers the previews that are being made.
var making atomic.Int64

// makePreview has programs make one that are on every Omarchy. The one for wallpapers also takes videos.
// It is of a file, and made from that or from what was drawn after it.
func makePreview(h *Host, file, from, small string) error {
	// Two readings may be making the same one.
	unfinished := fmt.Sprintf("%s.%d.new", h.Path(small), making.Add(1))
	program, args := "ffmpegthumbnailer", []string{"-i", from, "-o", unfinished, "-s", "480", "-q", "8", "-c", "jpeg"}
	if strings.EqualFold(path.Ext(from), ".svg") {
		program, args = "rsvg-convert", []string{"-w", "96", "-h", "96", "--keep-aspect-ratio", "-o", unfinished, from}
	}
	if !h.Has(program) {
		return errNoPreview
	}
	if err := os.MkdirAll(h.Path(path.Dir(small)), 0o700); err != nil {
		return err
	}
	// Whoever looks finds all of it or nothing.
	defer os.Remove(unfinished)
	if _, err := h.Slow(previewWithin, program, args...); err != nil {
		// Or it would be tried again with every reading.
		return errors.Join(err, os.WriteFile(h.Path(small), nil, 0o600))
	}
	if err := os.Rename(unfinished, h.Path(small)); err != nil {
		return err
	}
	dropEarlier(h.Path(h.Home(previews)), path.Base(previewsOf(h, file)), path.Base(small))
	return nil
}

// dropEarlier removes the previews that begin like this, except this one and the one before it, which the window
// shows until it hears of the new one. Every theme draws the icons of all apps again.
func dropEarlier(dir, begins, except string) {
	var earlier []os.FileInfo
	all, _ := os.ReadDir(dir)
	for _, e := range all {
		name := e.Name()
		if !strings.HasPrefix(name, begins) || name == except || strings.HasSuffix(name, ".new") {
			continue
		}
		if about, err := e.Info(); err == nil {
			earlier = append(earlier, about)
		}
	}
	slices.SortFunc(earlier, func(a, b os.FileInfo) int { return b.ModTime().Compare(a.ModTime()) })
	for i, about := range earlier {
		if i > 0 {
			_ = os.Remove(path.Join(dir, about.Name()))
		}
	}
}

// tidyPreviews removes old ones, such as those of themes that are gone. One that is still of use is
// made again in a moment.
func tidyPreviews(dir string, now time.Time) {
	all, _ := os.ReadDir(dir)
	for _, e := range all {
		if about, err := e.Info(); err == nil && now.Sub(about.ModTime()) > 90*24*time.Hour {
			_ = os.Remove(path.Join(dir, e.Name()))
		}
	}
}
