package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "graphics.memory_limit", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: memoryLimits,
		Read: func(h *Host) (string, error) {
			if _, err := builtIn(h); err != nil {
				return "", err
			}
			return memoryLimit(h)
		},
		Write: setMemoryLimit,
	})
}

// builtIn is the card that shares the memory of the machine.
func builtIn(h *Host) (card, error) {
	all, err := cards(h)
	if err != nil {
		return card{}, err
	}
	for _, c := range all {
		names, _ := h.List(c.dir + "/hwmon")
		for _, name := range names {
			// Only one of those has a sensor for the part between processor and memory.
			if label, _ := trimmed(h, c.dir+"/hwmon/"+name+"/in1_label"); label == "vddnb" {
				return c, nil
			}
		}
	}
	return card{}, Lacks("built-in AMD graphics")
}

const byDefault = "default"

// memoryLimit is in GB, as it is after the next start.
func memoryLimit(h *Host) (string, error) {
	_, pages := limitedIn(h)
	if pages == 0 {
		return byDefault, nil
	}
	return decimal(round(pages*pageSize/gibibyte, 1)), nil
}

func totalMemory(h *Host) (float64, error) {
	text, err := h.Text("/proc/meminfo")
	if err != nil {
		return 0, err
	}
	for l := range strings.Lines(text) {
		if f := strings.Fields(l); len(f) >= 2 && f[0] == "MemTotal:" {
			v, err := strconv.ParseFloat(f[1], 64)
			return v * 1024, err
		}
	}
	return 0, errors.New("/proc/meminfo has no total")
}

func memoryLimits(h *Host) ([]Option, error) {
	total, err := totalMemory(h)
	if err != nil {
		return nil, err
	}
	all := options(byDefault, "Default (half of the memory)")
	for _, share := range []float64{0.625, 0.75, 0.875} {
		// The rest is for the system and the programs.
		if gb := math.Floor(total / gibibyte * share); total/gibibyte-gb >= 4 {
			all = append(all, Option{Value: decimal(gb), Label: fmt.Sprintf("%.0f GB", gb)})
		}
	}
	now, err := memoryLimit(h)
	all = withOption(all, now, now+" GB")
	size := func(o Option) float64 { gb, _ := strconv.ParseFloat(o.Value, 64); return gb } // the default is first
	slices.SortStableFunc(all, func(a, b Option) int { return cmp.Compare(size(a), size(b)) })
	return all, err
}

// setMemoryLimit changes the line that has it, wherever that is, as the last one counts. It takes a while: the boot
// images have the kernel's options in them.
func setMemoryLimit(h *Host, to string) error {
	if !h.Has("omarchy-boot-cmdline") {
		return Absent("this Omarchy can't change the kernel's options")
	}
	file, _ := limitedIn(h)
	pages := ""
	if to != byDefault {
		gb, err := strconv.ParseFloat(to, 64)
		if err != nil || gb < 1 {
			return fmt.Errorf("%q is not a size in GB", to)
		}
		pages = limitName + "=" + strconv.FormatFloat(math.Round(gb*gibibyte/pageSize), 'f', 0, 64)
	}
	ours := limineParts + limitGroup + ".conf"
	elsewhere := file != "" && file != ours
	switch {
	case file == "" && pages == "":
		return nil
	case elsewhere && pages == "":
		return asRoot(h, limitInFile, "", file, "")
	case elsewhere:
		return asRoot(h, limitInFile, "", file, `\1`+pages)
	case pages == "":
		return asRoot(h, limitInGroup, "", "unset", limitGroup)
	}
	return asRoot(h, limitInGroup, "", "set", limitGroup, pages)
}

var limitShape = regexp.MustCompile(`(^|[\s"])ttm\.pages_limit=(\d+)`)

// limitedIn is the file with the limit for the next start, the last one if several have it, and how many pages it says.
func limitedIn(h *Host) (file string, pages float64) {
	names, _ := h.List(limineParts)
	var files []string
	for _, name := range names {
		if strings.HasSuffix(name, ".conf") {
			files = append(files, limineParts+name)
		}
	}
	slices.Sort(files)
	for _, at := range append(files, limineMain) {
		text, _ := h.Text(at)
		for l := range strings.Lines(text) {
			if m := limitShape.FindStringSubmatch(l); m != nil && !strings.HasPrefix(strings.TrimSpace(l), "#") {
				file = at
				pages, _ = strconv.ParseFloat(m[2], 64)
			}
		}
	}
	return file, pages
}

const (
	limitName   = "ttm.pages_limit"
	limitGroup  = "atmos-graphics-memory"
	limineMain  = "/etc/default/limine"
	limineParts = "/etc/limine-entry-tool.d/"
	pageSize    = 4096
	gibibyte    = 1 << 30
	// limitInGroup gets what omarchy-boot-cmdline takes.
	limitInGroup = `omarchy-boot-cmdline "$@" && omarchy-boot-rebuild`
	// limitInFile gets a file, and what the limit in it becomes, where \1 is the space before it.
	limitInFile = `sed -i -E "s/( ?)ttm\.pages_limit=[0-9]+/$2/g" "$1" && omarchy-boot-rebuild`
)
