package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Register(Timeseries{Name: "gpu.usage", Unit: Percent, Every: polled, Keep: day(), Read: Each(eachCard(cardNumber("gpu_busy_percent")))})
	Register(Timeseries{Name: "gpu.memory_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: Each(eachCard(cardNumber("mem_info_vram_used")))})
	Register(Timeseries{Name: "gpu.power", Unit: Watts, Every: polled, Keep: day(), Read: Each(eachCard(cardPower))})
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
