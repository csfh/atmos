package metrics

import (
	"fmt"
	"os"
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
}

// trashes are the folders with what the user has thrown away: the one at home, and one on each other drive that
// something was deleted on.
func trashes(h *Host) []string {
	all := []string{h.Home(".local/share/Trash")}
	disks, _ := mounts(h) // without them it is the one at home
	id := strconv.Itoa(os.Getuid())
	for _, disk := range disks {
		at := strings.TrimSuffix(disk["path"].(string), "/")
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
