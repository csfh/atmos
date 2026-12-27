package metrics

import (
	"errors"
	"io/fs"
	"regexp"
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Level{
		Name: "startup.menu_time", Unit: Seconds, Min: 0, Max: 30, Step: 1, On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			text, err := h.File(limineFile)
			if errors.Is(err, fs.ErrPermission) {
				return 0, Absent("only the administrator can read the settings of the boot menu")
			}
			if err != nil {
				return 0, Lacks("Limine boot menu")
			}
			if m := menuTime.FindStringSubmatch(string(text)); m != nil {
				if m[1] == "no" { // it waits until somebody chooses
					return 0, Absent("the boot menu waits until you choose")
				}
				return strconv.ParseFloat(m[1], 64)
			}
			return 5, nil // as Limine has it
		},
		// Limine may check that nobody has changed its file, and then has to be told that it was meant.
		Write: func(h *Host, seconds float64) error {
			return asRoot(h, setMenuTime, "", limineFile, decimal(seconds), limineMain, limineParts)
		},
	})
}

var menuTime = regexp.MustCompile(`(?m)^timeout:\s*(\d+|no)\s*$`)

// setMenuTime gets the file and the seconds, and then where it says whether Limine checks that file.
const setMenuTime = `if grep -q "^timeout:" "$1"; then sed -i "s/^timeout:.*/timeout: $2/" "$1"; else sed -i "1i timeout: $2" "$1"; fi && if grep -qsE '^ENABLE_ENROLL_LIMINE_CONFIG="?yes' "$3" "$4"*.conf; then limine-enroll-config; fi`

const limineFile = "/boot/limine.conf"
