package metrics

import (
	"fmt"
	"net/url"
	"os"
	"path"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "disks.trash", Read: trash})
	Offer(Action{Name: "disks.empty_trash", Run: func(h *Host, _ Args) (string, error) {
		// The service behind it deletes one by one, and there may be many.
		_, err := h.Do(Do{Name: "gio", Args: []string{"trash", "--empty"}, Within: 5 * time.Minute})
		return "", err
	}})
	Offer(Action{
		Name: "disks.restore", Takes: []Column{TextColumn("file")}, Changes: named(func(_ *Host, a Args) string { return path.Base(a.Text("file")) }),
		Run: func(h *Host, a Args) (string, error) {
			file, err := chosen(h, a.Text("file"))
			if err == nil {
				err = restore(h, file)
			}
			return "", About("file", err)
		},
	})
}

// What the trash writes of each thing in it.
var (
	thrownFrom = regexp.MustCompile(`(?m)^Path=(.+)$`)
	thrownAt   = regexp.MustCompile(`(?m)^DeletionDate=(.+)$`)
)

func noted(shape *regexp.Regexp, text string) string {
	if found := shape.FindStringSubmatch(text); found != nil {
		return found[1]
	}
	return ""
}

// throwAway puts a file or a folder in the trash, from where restored brings it back.
func throwAway(h *Host, file string) error { return slowly(h, "gio", "trash", file) }

func restored(file string) *Step { return Back("disks.restore", Args{"file": file}) }

// restore puts back what was thrown away from there last.
func restore(h *Host, file string) error {
	var from, info, last string
	for _, dir := range trashes(h) {
		names, _ := h.List(dir + "/info") // most drives have no trash
		for _, name := range names {
			text, err := h.Text(dir + "/info/" + name)
			if err != nil {
				return err
			}
			at, err := url.PathUnescape(noted(thrownFrom, text))
			if !path.IsAbs(at) { // on another drive it is told from the top of that
				at = path.Join(path.Dir(strings.TrimSuffix(dir, "/"+strconv.Itoa(os.Getuid()))), at)
			}
			// Within a second it is the file of the later one that tells.
			when := noted(thrownAt, text)
			if of, err := os.Stat(h.Path(dir + "/info/" + name)); err == nil {
				when += of.ModTime().UTC().Format(" 2006-01-02T15:04:05.000000000")
			}
			if err == nil && at == file && when >= last {
				from, info, last = dir+"/files/"+strings.TrimSuffix(name, ".trashinfo"), dir+"/info/"+name, when
			}
		}
	}
	switch {
	case from == "":
		return fmt.Errorf("%s isn't in the trash", path.Base(file))
	case h.Exists(file):
		return fmt.Errorf("there is another %s now", path.Base(file))
	}
	if err := os.MkdirAll(h.Path(path.Dir(file)), 0o755); err != nil {
		return err
	}
	if err := h.Rename(from, file); err != nil {
		return err
	}
	return os.Remove(h.Path(info))
}

// trashes are the folders with what the user has thrown away: the one at home, and one on each other drive that
// something was deleted on.
func trashes(h *Host) []string {
	all := []string{h.Home(".local/share/Trash")}
	disks, _ := mounts(h) // without them it is the one at home
	id := strconv.Itoa(os.Getuid())
	for _, disk := range disks {
		at := strings.TrimSuffix(disk.Text("path"), "/")
		all = append(all, at+"/.Trash-"+id, at+"/.Trash/"+id)
	}
	return all
}

// trash is how much room what was thrown away still takes.
func trash(h *Host) (string, error) {
	args := []string{"-sB1", "--"}
	var signs []string
	for _, dir := range trashes(h) {
		// It stays there with nothing in it. What can't be looked at isn't the user's.
		if files, err := h.List(dir + "/files"); err == nil && len(files) > 0 {
			args, signs = append(args, dir), append(signs, dir+"/files")
		}
	}
	if len(signs) == 0 {
		return "Empty", nil
	}
	// There may be a hundred thousand files in it, and only as a whole do they come and go.
	out, err := h.CommandWhile(h.SignOf(signs...), "du", args...)
	total, read := 0.0, false
	for l := range strings.Lines(out) {
		size, _, _ := strings.Cut(l, "\t")
		if v, err := strconv.ParseFloat(size, 64); err == nil {
			total, read = total+v, true
		}
	}
	if !read {
		if err == nil {
			err = fmt.Errorf("du said %q", strings.TrimSpace(out))
		}
		return "", err
	}
	return stored(total), nil
}

// stored is a size as the Disks page writes that of a drive.
func stored(bytes float64) string {
	unit := 0
	for bytes >= 999.5 && unit < 4 {
		bytes, unit = bytes/1000, unit+1
	}
	places := 0
	if unit > 0 && bytes < 99.95 {
		places = 1
	}
	return strconv.FormatFloat(round(bytes, places), 'f', -1, 64) + " " + [...]string{"B", "KB", "MB", "GB", "TB"}[unit]
}
