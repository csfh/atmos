package metrics

import (
	"cmp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "startup.kernel", On: Every(time.Minute), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			out, err := h.Command("omarchy-kernel", "list")
			var all []Option
			for name := range strings.FieldsSeq(out) {
				all = append(all, Option{Value: name, Label: kernelName(name)})
			}
			return all, err
		},
		Read: func(h *Host) (string, error) {
			if !h.Has("omarchy-kernel") {
				return "", Absent("this Omarchy can't choose the kernel")
			}
			now, err := line(h, "omarchy-kernel", "get")
			if err == nil && now == "" {
				err = Absent("the boot menu decides which kernel starts")
			}
			return now, err
		},
		Write: func(h *Host, name string) error {
			if err := oneWord(name); err != nil {
				return err
			}
			return h.Admin("omarchy-kernel", "set", name)
		},
	})
}

func kernelName(name string) string {
	return cmp.Or(map[string]string{
		"linux": "Arch", "linux-omarchy": "Omarchy", "linux-lts": "Long-term support", "linux-zen": "Zen", "linux-hardened": "Hardened",
	}[name], name)
}
