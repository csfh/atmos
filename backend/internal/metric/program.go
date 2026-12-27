package metric

import (
	"os"
	"path/filepath"
	"strings"
)

// Has is whether a program is installed.
func (h *Host) Has(name string) bool {
	if h.root != "" {
		return h.Exists("/usr/bin/" + name)
	}
	_, err := program(name)
	return err == nil
}

// program is where one is installed. It is looked for as in the session, whose PATH can be longer than that of atmosd.
func program(name string) (string, error) {
	for _, line := range session.environment() {
		path, ok := strings.CutPrefix(line, "PATH=")
		if !ok {
			continue
		}
		for _, dir := range filepath.SplitList(path) {
			file := filepath.Join(dir, name)
			if info, err := os.Stat(file); err == nil && info.Mode().IsRegular() && info.Mode()&0o111 != 0 {
				return file, nil
			}
		}
	}
	return "", Absent(name + " is not installed")
}
