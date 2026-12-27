package metrics

import (
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// It counts from the next start, as swap would have to be emptied first.
	Register(Choice{
		Name: "memory.swap_compression", On: Every(time.Minute), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			text, err := h.Text("/sys/block/zram0/comp_algorithm")
			var all []Option
			for name := range strings.FieldsSeq(strings.Trim(text, "\n")) {
				name = strings.Trim(name, "[]")
				if about := compressions[name]; about != "" {
					all = append(all, Option{Value: name, Label: about})
				}
			}
			return all, err
		},
		Read: func(h *Host) (string, error) {
			text, err := h.Text("/sys/block/zram0/comp_algorithm")
			if err != nil || text == "" {
				return "", Lacks("compressed swap")
			}
			now, err := swapFormat.read(h)
			if now, _, _ = strings.Cut(now, "("); err != nil || strings.TrimSpace(now) != "" {
				now, _, _ = strings.Cut(strings.TrimSpace(now), " ")
				return now, err
			}
			_, running, _ := strings.Cut(text, "[")
			running, _, _ = strings.Cut(running, "]")
			return running, nil
		},
		Write: swapFormat.write,
	})
}

// compressions are those of swap in memory that are worth choosing between. The others are slower and no smaller.
var compressions = map[string]string{
	"lzo-rle": "LZO-RLE, balanced", "lz4": "LZ4, fastest", "zstd": "Zstandard, smallest",
}
