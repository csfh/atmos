package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "power.boost", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := firstNumber(h, boostFile)
			return v != 0, err
		},
		Write: func(h *Host, on bool) error {
			if on { // as it starts by itself
				return asRoot(h, `echo 1 > "$2" && rm -f "$1"`, "", boostRule, boostFile)
			}
			return asRoot(h, `echo 0 > "$2" && `+writeFile, byAtmos+"\nw "+boostFile+" - - - - 0\n", boostRule, boostFile)
		},
	})
}

const (
	boostFile = "/sys/devices/system/cpu/cpufreq/boost"
	boostRule = "/etc/tmpfiles.d/zz-atmos.conf"
)
