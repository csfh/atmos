package metrics

import (
	"errors"
	"slices"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// secureBootFile is the firmware's own word on it: four bytes that are the same for all such files, and then one.
const secureBootFile = "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"

func init() {
	onOff := map[bool]string{true: "On", false: "Off"}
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
		return onOff[said[4] == 1], nil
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
		return onOff[encrypted], nil
	}})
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
