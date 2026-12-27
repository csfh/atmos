package metrics

import (
	"context"
	"encoding/binary"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"syscall"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy saves screenshots as PNG and recordings as MP4, and has no setting for that. So atmosd
// turns each new one into the format that is wanted, however it was taken.
func init() {
	Register(Choice{
		Name: "capture.screenshot_format", Options: []string{"png", "jpg", "webp"}, On: Every(polled), Keep: NoHistory,
		Read:  format("capture.screenshot_format", "magick", "png"),
		Write: func(h *Host, v string) error { return setOwn(h, "capture.screenshot_format", v, "png") },
	})
	Register(Choice{
		Name: "capture.recording_format", Options: []string{"mp4", "mkv", "webm", "gif"}, On: Every(polled), Keep: NoHistory,
		Read:  format("capture.recording_format", "ffmpeg", "mp4"),
		Write: func(h *Host, v string) error { return setOwn(h, "capture.recording_format", v, "mp4") },
	})
	Attend(Duty{
		Name: "capture.screenshots", Follows: []string{"capture.screenshot_format", "capture.screenshot_folder"},
		Run: func(ctx context.Context, h *Host) error {
			return convertNew(ctx, h, "capture.screenshot", converter{prefix: "screenshot-", from: ".png", make: picture})
		},
	})
	Attend(Duty{
		Name: "capture.recordings", Follows: []string{"capture.recording_format", "capture.recording_folder"},
		Run: func(ctx context.Context, h *Host) error {
			return convertNew(ctx, h, "capture.recording", converter{prefix: "screenrecording-", from: ".mp4", make: video})
		},
	})
}

func format(name, program, usual string) func(*Host) (string, error) {
	return func(h *Host) (string, error) {
		if !h.Has(program) {
			return "", Absent(program + ", which changes the format, is not installed")
		}
		return own(h, name, usual)
	}
}

func picture(h *Host, from, to string) error {
	// JPEG has no see-through parts, such as around a window with a shadow.
	args := []string{from, "-quality", "92"}
	if strings.HasSuffix(to, ".jpg") {
		args = append(args, "-background", "white", "-flatten")
	}
	return h.Run("magick", append(args, to)...)
}

func video(h *Host, from, to string) error {
	if err := videoTo(h, from, to); err != nil {
		return err
	}
	if !strings.HasSuffix(to, ".mkv") { // the others can take longer than anybody waits for
		_ = h.Run("omarchy-notification-send", "The recording is converted", strings.TrimPrefix(filepath.Base(to), ".atmos-"))
	}
	return nil
}

func videoTo(h *Host, from, to string) error {
	var how []string
	switch filepath.Ext(to) {
	case ".mkv":
		how = []string{"-map", "0", "-c", "copy"}
	case ".webm":
		how = []string{"-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus"}
	case ".gif":
		how = []string{"-vf", "fps=15,scale='min(960,iw)':-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"}
	}
	args := append([]string{"ffmpeg", "-nostdin", "-y", "-loglevel", "error", "-i", from}, how...)
	_, err := h.Do(Do{Name: "nice", Args: append(args, to), Within: 6 * time.Hour})
	return err
}

// converter gives new files in a folder another format.
type converter struct {
	folder, prefix, from, to string
	make                     func(h *Host, from, to string) error
	// settle is how long a file must be left alone first, and linger how long it stays after:
	// the message about it has buttons that open it.
	settle, linger time.Duration
}

func convertNew(ctx context.Context, h *Host, what string, c converter) error {
	to, err := h.Value(what + "_format")
	if err != nil || "."+to.(string) == c.from {
		return nil // it can't be done, or needn't be
	}
	dir, err := h.Value(what + "_folder")
	if err != nil {
		return err
	}
	c.folder, c.to = expand(h, dir.(string)), "."+to.(string)
	c.settle, c.linger = 2*time.Second, time.Minute
	return c.run(ctx, h)
}

// made is a file that has its new format, and what it was then.
type made struct {
	changed time.Time
	until   time.Time
}

func (c converter) run(ctx context.Context, h *Host) error {
	if err := os.MkdirAll(c.folder, 0o755); err != nil {
		return err
	}
	news, err := written(ctx, c.folder)
	if err != nil {
		return err
	}
	q := queue{c, map[string]time.Time{}, map[string]made{}, map[string]bool{}}
	defer func() {
		for from, m := range q.done {
			c.replace(from, m)
		}
	}()
	tick := time.NewTicker(max(c.settle/4, time.Millisecond))
	defer tick.Stop()
	for {
		select {
		case name, more := <-news:
			if !more && ctx.Err() == nil {
				return fmt.Errorf("%s can't be watched any more", c.folder)
			}
			q.add(name)
		case now := <-tick.C:
			q.work(ctx, h, now)
		}
		if ctx.Err() != nil {
			return nil
		}
	}
}

// queue is the files that are to be converted, by when that is due, and those that were.
type queue struct {
	converter
	due  map[string]time.Time
	done map[string]made
	// ours are the files that this has made, which it may replace.
	ours map[string]bool
}

// Omarchy finishes a recording in a second file, which then takes its place.
const unfinishedCopy = "-processed"

func (q queue) add(name string) {
	if strings.HasPrefix(name, q.prefix) && strings.HasSuffix(name, q.from) && !strings.HasSuffix(name, unfinishedCopy+q.from) {
		q.due[filepath.Join(q.folder, name)] = time.Now().Add(q.settle)
	}
}

// work converts what is due by now, and removes the originals that have stayed for long enough.
func (q queue) work(ctx context.Context, h *Host, now time.Time) {
	for from, at := range q.due {
		if now.Before(at) {
			continue
		}
		if _, err := os.Stat(strings.TrimSuffix(from, q.from) + unfinishedCopy + q.from); err == nil {
			q.due[from] = now.Add(q.settle)
			continue
		}
		delete(q.due, from)
		m, err := q.convert(h, from, q.ours)
		if ctx.Err() != nil {
			return
		}
		if err != nil {
			fmt.Fprintf(os.Stderr, "atmosd: %s: %v\n", from, err)
			continue
		}
		q.done[from] = m
	}
	for from, m := range q.done {
		if _, again := q.due[from]; !again && now.After(m.until) {
			delete(q.done, from)
			q.replace(from, m)
		}
	}
}

// convert writes the new file beside the old one. It never takes the place of a file that was
// there before.
func (c converter) convert(h *Host, from string, ours map[string]bool) (made, error) {
	was, err := os.Stat(from)
	if err != nil {
		return made{}, err
	}
	to := strings.TrimSuffix(from, c.from) + c.to
	if _, err := os.Stat(to); err == nil && !ours[to] {
		return made{}, fmt.Errorf("%s already exists", filepath.Base(to))
	}
	part := filepath.Join(c.folder, ".atmos-"+filepath.Base(to))
	defer os.Remove(part)
	if err := c.make(h.Fresh(), from, part); err != nil {
		return made{}, err
	}
	if info, err := os.Stat(part); err != nil || info.Size() == 0 {
		return made{}, errors.Join(errors.New("the converted file is empty"), err)
	}
	_ = os.Chtimes(part, was.ModTime(), was.ModTime())
	if err := os.Rename(part, to); err != nil {
		return made{}, err
	}
	ours[to] = true
	return made{changed: was.ModTime(), until: time.Now().Add(c.linger)}, nil
}

// replace removes the original, unless it was changed since. A GIF has no sound and few colors,
// so then it stays.
func (c converter) replace(from string, m made) {
	if now, err := os.Stat(from); c.to == ".gif" || err != nil || !now.ModTime().Equal(m.changed) {
		return
	}
	if err := os.Remove(from); err != nil {
		fmt.Fprintln(os.Stderr, "atmosd:", err)
	}
}

// written tells the names of files that were finished in, or moved into, a folder. It closes when
// ctx ends or the folder goes.
func written(ctx context.Context, folder string) (<-chan string, error) {
	fd, err := syscall.InotifyInit1(syscall.IN_NONBLOCK | syscall.IN_CLOEXEC)
	if err != nil {
		return nil, err
	}
	in := os.NewFile(uintptr(fd), "inotify")
	const wanted = syscall.IN_CLOSE_WRITE | syscall.IN_MOVED_TO | syscall.IN_DELETE_SELF | syscall.IN_MOVE_SELF | syscall.IN_ONLYDIR
	if _, err := syscall.InotifyAddWatch(fd, folder, wanted); err != nil {
		in.Close()
		return nil, fmt.Errorf("%s: %w", folder, err)
	}
	names := make(chan string)
	var closing sync.Once
	end := func() { closing.Do(func() { in.Close() }) }
	context.AfterFunc(ctx, end)
	go func() {
		defer close(names)
		defer end()
		buffer := make([]byte, 64<<10)
		for {
			n, err := in.Read(buffer)
			if err != nil {
				return
			}
			for left := buffer[:n]; len(left) >= syscall.SizeofInotifyEvent; {
				what := binary.NativeEndian.Uint32(left[4:])
				size := syscall.SizeofInotifyEvent + int(binary.NativeEndian.Uint32(left[12:]))
				name := strings.TrimRight(string(left[syscall.SizeofInotifyEvent:size]), "\x00")
				left = left[size:]
				if what&(syscall.IN_DELETE_SELF|syscall.IN_MOVE_SELF|syscall.IN_IGNORED) != 0 {
					return
				}
				select {
				case names <- name:
				case <-ctx.Done():
					return
				}
			}
		}
	}()
	return names, nil
}
