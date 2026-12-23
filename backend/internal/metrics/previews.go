package metrics

import (
	"crypto/md5"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"path"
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
		err = makePreview(p.h, file, small)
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

var errNoPreview = errors.New("it has no preview")

// previewOf is where the preview of a file is, or would be: then with os.ErrNotExist. A file that
// changes gets another.
func previewOf(h *Host, file string) (string, error) {
	about, err := os.Stat(h.Path(file))
	if err != nil {
		return "", err
	}
	id := md5.Sum(fmt.Appendf(nil, "%s\t%d\t%d", file, about.Size(), about.ModTime().UnixNano()))
	small := h.Home(previews + hex.EncodeToString(id[:]))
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
func makePreview(h *Host, file, small string) error {
	// Two readings may be making the same one.
	unfinished := fmt.Sprintf("%s.%d.new", h.Path(small), making.Add(1))
	program, args := "ffmpegthumbnailer", []string{"-i", file, "-o", unfinished, "-s", "480", "-q", "8", "-c", "jpeg"}
	if strings.EqualFold(path.Ext(file), ".svg") {
		program, args = "rsvg-convert", []string{"-w", "96", "-h", "96", "--keep-aspect-ratio", "-o", unfinished, file}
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
	return os.Rename(unfinished, h.Path(small))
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
