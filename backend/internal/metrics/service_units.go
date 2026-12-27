package metrics

import (
	"fmt"
	"hash/fnv"
	"io/fs"
	"path/filepath"
	"sync"
	"time"
)

type unitFile struct {
	UnitFile string `json:"unit_file"`
	State    string
}

// unitFiles is what systemd said of the installed services. It reads every one of them for that, which
// takes it a quarter of a second, so it is only asked again when something in its folders is another.
type unitFiles struct {
	mu    sync.Mutex
	dirs  []string
	stamp string
	asked time.Time
	known []unitFile
}

// files are the installed services. Without folders to look at, they are not kept.
func (u *unitFiles) files(now time.Time, folders func() ([]string, error), ask func() ([]unitFile, error)) ([]unitFile, error) {
	u.mu.Lock()
	defer u.mu.Unlock()
	if age := now.Sub(u.asked); len(u.dirs) > 0 && age >= 0 && age < 5*time.Minute && u.stamp == stampOf(u.dirs) {
		return u.known, nil
	}
	u.dirs = nil
	dirs, err := folders()
	if err != nil {
		return nil, err
	}
	// Before it is asked: what changes while systemd is reading is noticed the next time.
	stamp := stampOf(dirs)
	known, err := ask()
	if err != nil {
		return nil, err
	}
	u.dirs, u.stamp, u.asked, u.known = dirs, stamp, now, known
	return known, nil
}

var servicesInstalled = map[bool]*unitFiles{false: {}, true: {}}

// stampOf is another one when anything in the folders is, or in those in them: a service starts with the
// machine because of a link in multi-user.target.wants.
func stampOf(dirs []string) string {
	sum := fnv.New128a()
	for _, dir := range dirs {
		// With the slash, a folder that is a link is followed.
		_ = filepath.WalkDir(dir+"/", func(path string, e fs.DirEntry, err error) error {
			if err != nil {
				return nil
			}
			about, err := e.Info()
			if err == nil {
				fmt.Fprintln(sum, path, about.Size(), about.ModTime().UnixNano())
			}
			return nil
		})
	}
	return string(sum.Sum(nil))
}
