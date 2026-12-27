package metrics

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// secureBootFile is the firmware's own word on it: four bytes that are the same for all such files, and then one.
const secureBootFile = "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"

func init() {
	Register(Fact{Name: "security.secure_boot", Read: func(h *Host) (string, error) {
		if !h.Exists(secureBootFile) {
			return "", Absent("not supported by this machine's firmware")
		}
		said, err := h.File(secureBootFile)
		if err == nil && len(said) != 5 {
			err = errors.New("the firmware gave no clear answer")
		}
		if err != nil {
			return "", err
		}
		return onOrOff(said[4] == 1), nil
	}})
	Register(Fact{Name: "security.drive_encryption", Read: func(h *Host) (string, error) {
		all, err := blocks(h)
		if err != nil {
			return "", err
		}
		found, encrypted := holding(all, "/")
		if !found {
			return "", errors.New("the system drive wasn't found")
		}
		return onOrOff(encrypted), nil
	}})
	Register(Text{
		Name: "security.passwordless_start", On: Every(10 * time.Second), Keep: NoHistory, Without: "Off",
		Read: func(h *Host) (string, error) {
			all, err := blocks(h)
			if err != nil {
				return "", err
			}
			if found, encrypted := holding(all, "/"); found && !encrypted {
				return "", Absent("the system drive isn't encrypted")
			}
			return passwordlessStart(h)
		},
	})
}

// The option of Omarchy that has the system drive unlock itself, for which it leaves the key where the machine starts
// from. It counts how often that is still to happen, and takes it to be on only with both files.
const (
	unlocksState = "/var/lib/omarchy/passwordless-login"
	unlocksImage = "/etc/mkinitcpio.conf.d/99-omarchy-passwordless-login.conf"
)

// passwordlessStart is when that happens next, or "" where it is off.
func passwordlessStart(h *Host) (string, error) {
	if !h.Exists(unlocksState) || !h.Exists(unlocksImage) {
		return "", nil
	}
	text, err := h.Text(unlocksState)
	if err != nil {
		return "", err
	}
	said := map[string]string{}
	for l := range strings.Lines(text) {
		name, value, _ := strings.Cut(strings.TrimSpace(l), "=")
		said[name] = value
	}
	if said["MODE"] == "always" {
		return "Always", nil
	}
	left, err := strconv.ParseUint(said["REMAINING"], 10, 32)
	switch {
	case said["MODE"] != "count" || err != nil:
		return "", nil // off, as Omarchy takes it
	case left <= 1:
		return "Next start", nil
	}
	return fmt.Sprintf("Next %d starts", left), nil
}

// holding is whether one of these drives, or what is within one, has what is mounted at a path, and whether that is
// encrypted.
func holding(all []block, path string) (found, encrypted bool) {
	for _, b := range all {
		if slices.ContainsFunc(b.Mountpoints, func(at *string) bool { return at != nil && *at == path }) {
			return true, b.Type == "crypt"
		}
		if found, encrypted := holding(b.Children, path); found {
			return true, encrypted || b.Type == "crypt"
		}
	}
	return false, false
}
