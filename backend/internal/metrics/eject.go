package metrics

import (
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "disks.eject", Takes: []Column{TextColumn("device")}, Run: eject})
}

// ejects is whether it can be made ready to be taken out: it can be taken out at all, and is in use
// only because the desktop opened it as it was plugged in.
func (b block) ejects() bool {
	at := b.mounted()
	elsewhere := func(at string) bool { return !strings.HasPrefix(at, "/run/media/") }
	return (b.Tran == "usb" || b.RM || b.Hotplug) && len(at) > 0 && !slices.ContainsFunc(at, elsewhere)
}

// release closes everything on a drive, the innermost first.
func (b block) release(h *Host) error {
	for _, child := range b.Children {
		if err := child.release(h); err != nil {
			return err
		}
		if child.Type == "crypt" {
			if err := h.Run("udisksctl", "lock", "--no-user-interaction", "-b", b.Path); err != nil {
				return err
			}
		}
	}
	for _, at := range b.Mountpoints {
		if at == nil || *at == "" {
			continue
		}
		// Each time it takes away one of the places. What is still to be written is written first, which takes long on a
		// slow stick.
		_, err := h.Do(Do{Name: "udisksctl", Args: []string{"unmount", "--no-user-interaction", "-b", b.Path}, Within: 10 * time.Minute})
		if err != nil && strings.Contains(strings.ToLower(err.Error()), "busy") {
			return errors.New("the drive is in use. Close any files and programs that use it, then try again")
		}
		if err != nil {
			return err
		}
	}
	return nil
}

func eject(h *Host, a Args) (string, error) {
	all, err := blocks(h)
	if err != nil {
		return "", err
	}
	i := slices.IndexFunc(all, func(b block) bool { return b.Name == a.Text("device") && b.ejects() })
	if i < 0 {
		return "", fmt.Errorf("%q is not a drive that can be ejected", a.Text("device"))
	}
	if err := all[i].release(h); err != nil {
		return "", err
	}
	if all[i].Tran == "usb" {
		// Everything is written by now. This only stops it, which not all of them can do.
		_ = h.Run("udisksctl", "power-off", "--no-user-interaction", "-b", all[i].Path)
	}
	name := strings.TrimSpace(all[i].Model)
	if name == "" {
		name = "the drive"
	}
	return "You can now safely remove " + name + ".", nil
}
