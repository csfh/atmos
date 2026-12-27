package metrics

import (
	"cmp"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "disks.log_size", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options("50M", "50 MB", "100M", "100 MB", "250M", "250 MB", "500M", "500 MB", "1G", "1 GB", "4G", "4 GB")
			now, err := logSize.read(h)
			if now == "" {
				return append(options(byDefault, "Automatic"), all...), err
			}
			return withOption(all, now, now+"B"), err
		},
		Read: func(h *Host) (string, error) {
			now, err := logSize.read(h)
			return cmp.Or(now, byDefault), err
		},
		Write: func(h *Host, to string) error {
			if to == byDefault {
				to = ""
			}
			return logSize.write(h, to)
		},
	})
}
