package metrics

import (
	"cmp"
	"errors"
	"math"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "power.light", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: always(automatic, "Automatic", "100", "Bright", "20", "Dim", "0", "Off"),
		Read: powerLight, Write: setPowerLight,
	})
}

// powerLamp is the light in the power button of machines with the controller of a Chromebook, as a Framework has.
func powerLamp(h *Host) (string, error) {
	names, _ := h.List(lights)
	for _, name := range names {
		if strings.HasPrefix(name, "chromeos:") && strings.HasSuffix(name, ":power") {
			return name, nil
		}
	}
	return "", Lacks("power light that Linux can set")
}

const lampTrigger = "chromeos-auto"

func powerLight(h *Host) (string, error) {
	name, err := powerLamp(h)
	if err != nil {
		return "", err
	}
	triggers, err := h.File(lights + name + "/trigger")
	if err != nil {
		return "", err
	}
	if strings.Contains(string(triggers), "["+lampTrigger+"]") {
		return automatic, nil
	}
	now, err := firstNumber(h, lights+name+"/brightness")
	most, _ := firstNumber(h, lights+name+"/max_brightness")
	if err != nil || most <= 0 {
		return "", cmp.Or(err, errors.New("the light doesn't say how bright it is"))
	}
	return decimal(math.Round(now / most * 100)), nil
}

func setPowerLight(h *Host, to string) error {
	name, err := powerLamp(h)
	if err != nil {
		return err
	}
	match := []string{"SUBSYSTEM", "leds", "KERNEL", name}
	folder := lights + name + "/"
	if to == automatic {
		return lasting(h, "power.light", automatic, automatic, "", onDevice{folder + "trigger", lampTrigger})
	}
	percent, err := strconv.ParseFloat(to, 64)
	if err != nil {
		return err
	}
	most, err := firstNumber(h, folder+"max_brightness")
	if err != nil {
		return err
	}
	raw := decimal(math.Round(percent * most / 100))
	return lasting(h, "power.light", automatic, to, rule(match, onDevice{"trigger", "none"}, onDevice{"brightness", raw}),
		onDevice{folder + "trigger", "none"}, onDevice{folder + "brightness", raw})
}

const lights = "/sys/class/leds/"
