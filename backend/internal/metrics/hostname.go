package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{
		Name: "system.hostname", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) { return trimmed(h, "/proc/sys/kernel/hostname") },
		Check: func(name string) error {
			if !hostnameShape.MatchString(name) {
				return errors.New("a name can have up to 63 letters, digits, and dashes")
			}
			return nil
		},
		Write: rename,
	})
}

var hostnameShape = regexp.MustCompile(`^[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?$`)

// rename gives the machine another name. systemd asks for the password by itself.
func rename(h *Host, name string) error {
	was, err := trimmed(h, "/proc/sys/kernel/hostname")
	if err != nil {
		return err
	}
	if err := asking(h, "hostnamectl", "set-hostname", name); err != nil {
		return err
	}
	// A browser like Chrome marks its profile as in use with a link to "<machine>-<process>", and refuses to
	// open one that another machine uses. So they get the new name, as Omarchy does it.
	for _, depth := range []string{"*", "*/*"} {
		locks, _ := filepath.Glob(h.Path(h.Home(".config/" + depth + "/SingletonLock")))
		for _, lock := range locks {
			held, err := os.Readlink(lock)
			if err != nil {
				continue
			}
			process, ours := strings.CutPrefix(held, was+"-")
			if _, err := strconv.Atoi(process); !ours || err != nil {
				continue
			}
			// It is there all the time, or the browser would open the profile twice.
			next := lock + ".atmos"
			if os.Symlink(name+"-"+process, next) == nil && os.Rename(next, lock) != nil {
				_ = os.Remove(next)
			}
		}
	}
	return nil
}
