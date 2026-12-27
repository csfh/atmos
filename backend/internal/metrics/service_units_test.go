package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestInstalledServicesAreAskedForWhenTheyChange(t *testing.T) {
	dir := t.TempDir()
	wants := filepath.Join(dir, "multi-user.target.wants")
	unit := filepath.Join(dir, "a.service")
	do := func(err error) {
		t.Helper()
		if err != nil {
			t.Fatal(err)
		}
	}
	link := filepath.Join(t.TempDir(), "user") // as with dotfiles
	do(os.Symlink(dir, link))
	do(os.Mkdir(wants, 0o755))
	do(os.WriteFile(unit, []byte("[Install]"), 0o644))
	var u unitFiles
	now, times, failing := time.Now(), 0, false
	look := func(what string, asks bool) {
		t.Helper()
		before := times
		files, err := u.files(now, func() ([]string, error) {
			return []string{link, filepath.Join(dir, "none")}, nil
		}, func() ([]unitFile, error) {
			times++
			if failing {
				return nil, errors.New("no answer")
			}
			return []unitFile{{"a.service", "enabled"}}, nil
		})
		if (times > before) != asks {
			t.Errorf("%s: asked is %v", what, times > before)
		}
		if failing != (err != nil) || !failing && len(files) != 1 {
			t.Errorf("%s: %v, %v", what, files, err)
		}
	}
	look("at first", true)
	look("nothing changed", false)
	do(os.Symlink(unit, filepath.Join(wants, "a.service")))
	look("enabled", true)
	look("after that", false)
	do(os.Remove(filepath.Join(wants, "a.service")))
	look("disabled", true)
	do(os.WriteFile(unit, []byte("[Install]\nAlias=b.service"), 0o644))
	look("edited", true)
	look("after the edit", false)
	now = now.Add(6 * time.Minute)
	look("much later", true)
	failing = true
	now = now.Add(6 * time.Minute)
	look("no answer", true)
	failing = false
	look("again", true)
}
