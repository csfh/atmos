package metrics

import (
	"path/filepath"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{Name: "gpu.usage", Unit: Percent, Every: polled, Keep: day(), Read: Each(eachCard(cardNumber("gpu_busy_percent")))})
	Register(Timeseries{Name: "gpu.memory_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: Each(eachCard(cardNumber("mem_info_vram_used")))})
	Register(Timeseries{Name: "gpu.power", Unit: Watts, Every: polled, Keep: day(), Read: Each(eachCard(cardPower))})
}

// card is a graphics card: its folder below /sys, and its name for people.
type card struct{ dir, name string }

// address is where the card is plugged in, such as 0000:64:00.0.
func (c card) address(h *Host) string {
	device, err := filepath.EvalSymlinks(h.Path(c.dir))
	if err != nil {
		return ""
	}
	return filepath.Base(device)
}

func (c card) node() string { return filepath.Base(filepath.Dir(c.dir)) }

// cards lists the graphics cards, each with a name for people.
func cards(h *Host) ([]card, error) {
	names, err := h.List("/sys/class/drm")
	if err != nil {
		return nil, err
	}
	var out []card
	for _, name := range names {
		if number, ok := strings.CutPrefix(name, "card"); !ok || strings.ContainsFunc(number, func(r rune) bool { return r < '0' || r > '9' }) {
			continue
		}
		dir := "/sys/class/drm/" + name + "/device"
		out = append(out, card{dir: dir, name: cardName(h, dir, name)})
	}
	if len(out) == 0 {
		return nil, Absent("no graphics card")
	}
	return out, nil
}

// cardName finds a card in what lspci says, by its address.
func cardName(h *Host, dir, fallback string) string {
	device, err := filepath.EvalSymlinks(h.Path(dir))
	if err != nil {
		return fallback
	}
	for _, g := range graphics(h) {
		if g["address"] == filepath.Base(device) {
			return g["name"].(string)
		}
	}
	return fallback
}

// eachCard reads something of every card that tells it.
func eachCard(read func(*Host, card) (float64, bool)) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		all, err := cards(h)
		if err != nil {
			return nil, err
		}
		out := map[string]float64{}
		for _, c := range all {
			if v, ok := read(h, c); ok {
				out[c.name] = v
			}
		}
		if len(out) == 0 {
			return nil, Absent("not reported by the graphics driver")
		}
		return out, nil
	}
}

// cardNumber is a number that the driver of a card has in a file.
func cardNumber(file string) func(*Host, card) (float64, bool) {
	return func(h *Host, c card) (float64, bool) {
		v, err := firstNumber(h, c.dir+"/"+file)
		return v, err == nil
	}
}

func cardPower(h *Host, c card) (float64, bool) {
	monitors, _ := h.List(c.dir + "/hwmon")
	for _, m := range monitors {
		for _, file := range []string{"power1_average", "power1_input"} {
			if v, err := firstNumber(h, c.dir+"/hwmon/"+m+"/"+file); err == nil {
				return v / 1e6, true
			}
		}
	}
	return 0, false
}
