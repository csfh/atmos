package metric

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"syscall"
)

// unfinished is the name of a file that is still being written, about which nobody has asked.
var unfinished = regexp.MustCompile(`/\.[^/]*\.atmos-[^/]*$`)

// Why is an error as people are told it. What the system says of a file, such as "stat /home/me/a.jpg:
// no such file or directory", becomes "~/a.jpg doesn't exist". The rest of the error stays.
func Why(err error) string {
	said := err.Error()
	var of *fs.PathError
	var moved *os.LinkError
	var file string
	var cause, part error
	switch {
	case errors.As(err, &of):
		file, cause, part = of.Path, of.Err, of
	case errors.As(err, &moved):
		file, cause, part = moved.New, moved.Err, moved
	default:
		return said
	}
	file = unfinished.ReplaceAllString(file, "")
	if home := os.Getenv("HOME"); home != "" && home != "/" {
		if rest, ok := strings.CutPrefix(file, filepath.Clean(home)+"/"); ok {
			file = "~/" + rest
		}
	}
	var plain string
	switch {
	case file == "":
		return said
	case errors.Is(cause, fs.ErrNotExist):
		plain = file + " doesn't exist"
	case errors.Is(cause, fs.ErrPermission):
		plain = "access to " + file + " was denied"
	case errors.Is(cause, syscall.ENOSPC), errors.Is(cause, syscall.EDQUOT):
		plain = "there is no space left for " + file
	case errors.Is(cause, syscall.EROFS):
		plain = file + " is on a read-only drive"
	case errors.Is(cause, syscall.EISDIR):
		plain = file + " is a folder"
	case errors.Is(cause, syscall.ENOTDIR):
		plain = file + " is not in a folder"
	default:
		plain = file + ": " + cause.Error()
	}
	return strings.Replace(said, part.Error(), plain, 1)
}
