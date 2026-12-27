package metrics

import (
	"regexp"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "hardware.graphics", On: Every(time.Hour), Key: "address",
		Columns: []Column{TextColumn("address"), TextColumn("name"), TextColumn("driver"), NumberColumn("memory", Bytes).Optional(), TextColumn("version").Optional()},
		Read: func(h *Host) ([]Row, error) {
			rows := graphics(h)
			if len(rows) == 0 {
				return nil, Lacks("graphics card")
			}
			return rows, nil
		},
	})
}

var pciGraphics = regexp.MustCompile(`^(\S+) [^\[]*\[03\w\w\]: (.*?)(?: \[\w{4}:\w{4}\].*)?$`)

var pci sync.Map

// graphics lists the graphics cards that lspci finds. It is asked once in a while: live readings
// need the names every time, and cards seldom change.
func graphics(h *Host) []Row {
	if had, ok := pci.Load(h.Path("/")); ok && h.Now.Sub(had.(seen).at) < time.Hour {
		return had.(seen).rows
	}
	out, err := h.Command("lspci", "-Dnnk", "-d", "::03xx")
	if err != nil {
		return nil
	}
	rows := graphicsFrom(h, out)
	pci.Store(h.Path("/"), seen{h.Now, rows})
	return rows
}

type seen struct {
	at   time.Time
	rows []Row
}

func graphicsFrom(h *Host, out string) []Row {
	var rows []Row
	for l := range strings.Lines(out) {
		l = strings.TrimRight(l, "\n")
		if found := pciGraphics.FindStringSubmatch(l); found != nil {
			row := Row{"address": found[1], "name": cardTitle(found[2]), "driver": ""}
			if v, err := firstNumber(h, "/sys/bus/pci/devices/"+found[1]+"/mem_info_vram_total"); err == nil {
				row["memory"] = v
			}
			rows = append(rows, row)
		} else if driver, ok := strings.CutPrefix(strings.TrimSpace(l), "Kernel driver in use: "); ok && len(rows) > 0 {
			rows[len(rows)-1]["driver"] = driver
			// Those of the kernel have none of their own.
			if version, _ := trimmed(h, "/sys/module/"+strings.ReplaceAll(driver, "-", "_")+"/version"); version != "" {
				rows[len(rows)-1]["version"] = version
			}
		}
	}
	return rows
}

// cardTitle turns "Advanced Micro Devices, Inc. [AMD/ATI] Navi 21 [Radeon RX 6900 XT]" into
// "AMD Radeon RX 6900 XT".
func cardTitle(name string) string {
	maker, _, _ := strings.Cut(name, " ")
	for word, short := range map[string]string{"AMD": "AMD", "NVIDIA": "NVIDIA", "Intel": "Intel"} {
		if strings.Contains(name, word) {
			maker = short
		}
	}
	if open := strings.LastIndex(name, "["); open >= 0 && strings.HasSuffix(name, "]") {
		name, _, _ = strings.Cut(name[open+1:len(name)-1], " / ")
	}
	if strings.HasPrefix(name, maker) {
		return name
	}
	return maker + " " + name
}
