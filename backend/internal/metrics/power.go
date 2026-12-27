package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	powerProfiles = Service("org.freedesktop.UPower.PowerProfiles")
	upower        = Service("org.freedesktop.UPower")
	battery       = "/org/freedesktop/UPower/devices/DisplayDevice"
	device        = "org.freedesktop.UPower.Device."
)

const (
	boostFile = "/sys/devices/system/cpu/cpufreq/boost"
	boostRule = "/etc/tmpfiles.d/zz-atmos.conf"
	lights    = "/sys/class/leds/"
)

func init() {
	Register(Choice{
		Name:    "power.profile",
		Options: []string{"power-saver", "balanced", "performance"},
		On:      powerProfiles,
		Read:    powerProfile,
		Write:   func(h *Host, profile string) error { return h.Run("omarchy-powerprofiles-set", "autodetect", profile) },
		Keep:    500,
	})
	Register(Fact{Name: "power.hibernation", Read: hibernation})
	Register(Fact{Name: "power.hibernation_space", Read: hibernationSpace, Without: "None"})
	Register(Fact{Name: "power.firmware_settings", Read: firmwareSettings})
	Register(Timeseries{
		Name: "battery.charge", Unit: Percent, Every: 30 * time.Second,
		Read: One(func(h *Host) (float64, error) { return batteryNumber(h, "Percentage") }),
		Keep: Record(time.Minute, 48*time.Hour).ThenAverage(10*time.Minute, 60*24*time.Hour),
	})
	Register(Text{
		Name: "battery.state", On: upower, Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			state, err := batteryNumber(h, "State")
			names := []string{"Unknown", "Charging", "Discharging", "Empty", "Full", "Waiting to charge", "Waiting to discharge"}
			if i := int(state); err == nil && i > 0 && i < len(names) {
				return names[i], nil
			}
			return names[0], err
		},
	})
	Register(Level{
		Name: "battery.time_left", Unit: Seconds, Max: 24 * 3600, On: upower, Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			for _, field := range []string{"TimeToEmpty", "TimeToFull"} {
				if v, err := batteryNumber(h, field); err != nil || v > 0 {
					return v, err
				}
			}
			return 0, Absent("not known yet")
		},
	})
	Register(Toggle{
		Name: "battery.charge_limit", On: Every(30 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			switch state, err := line(h, "omarchy-battery-limit", "status"); {
			case err != nil:
				return false, err
			case state == "unsupported":
				// Then there is no more to say than of its charge.
				if _, err := h.Value("battery.charge"); err != nil && Code(err) == string(Unavailable) {
					return false, err
				}
				return false, Absent("this machine can't limit charging")
			default:
				return state == "on", nil
			}
		},
		Write: func(h *Host, on bool) error { return h.Run("omarchy-battery-limit", onOff(on)) },
	})
	for name, run := range map[string][]string{
		"power.lock": {"omarchy-system-lock"}, "power.suspend": {"systemctl", "suspend"},
		// These close the apps first, in a unit of their own, and tell by themselves if they fail.
		"power.log_out": {"omarchy-system", "logout"}, "power.restart": {"omarchy-system", "reboot"},
		"power.shut_down": {"omarchy-system", "shutdown"}, "power.firmware": {"omarchy-system", "firmware"},
		"power.hibernate": {"systemctl", "hibernate"},
	} {
		Offer(Action{Name: name, Run: func(h *Host, _ Args) (string, error) { return "", h.Run(run[0], run[1:]...) }})
	}
	Offer(Action{Name: "power.set_up_hibernation", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-hibernation-setup")
	}})
	Offer(Action{Name: "power.remove_hibernation", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-hibernation-remove")
	}})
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
	Register(Choice{
		Name: "power.light", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: always(automatic, "Automatic", "100", "Bright", "20", "Dim", "0", "Off"),
		Read: powerLight, Write: setPowerLight,
	})
}

// available is what is said of what this machine can do. What it can't has a reason.
const available = "Available"

// hibernation is whether the machine can hibernate, as Omarchy finds out for its own menu.
func hibernation(h *Host) (string, error) {
	if err := canSleep(h); err != nil {
		return "", err
	}
	// Such as while the kernel is locked down. Then there is no use in setting it up.
	if states, err := h.Text("/sys/power/state"); err == nil && !slices.Contains(strings.Fields(states), "disk") {
		return "", Absent("the kernel doesn't allow hibernation")
	}
	if _, err := h.Command("omarchy-hibernation-available"); err != nil {
		return "", Mendable("hibernation", "hibernation is not set up", Back("power.set_up_hibernation", nil))
	}
	return available, nil
}

// hibernationFile is where Omarchy has the machine write its memory, and as large as that.
const hibernationFile = "/swap/swapfile"

// hibernationSpace is how much of the drive hibernation takes, if any, whether or not the machine ever does.
func hibernationSpace(h *Host) (string, error) {
	swaps, err := h.Text("/proc/swaps")
	if err != nil {
		return "", err
	}
	for line := range strings.Lines(swaps) {
		if f := strings.Fields(line); len(f) > 2 && f[0] == hibernationFile {
			kib, err := strconv.ParseFloat(f[2], 64)
			if err != nil {
				return "", fmt.Errorf("/proc/swaps: %w", err)
			}
			return stored(kib * 1024), nil
		}
	}
	// Such as when setting it up was stopped halfway.
	if h.Exists(hibernationFile) {
		return "Not in use", nil
	}
	return "", nil
}

func firmwareSettings(h *Host) (string, error) {
	if !h.Exists("/sys/firmware/efi") {
		return "", Lacks("UEFI firmware")
	}
	return available, nil
}

func powerProfile(h *Host) (string, error) {
	return Property[string](h, powerProfiles, "/org/freedesktop/UPower/PowerProfiles",
		"org.freedesktop.UPower.PowerProfiles.ActiveProfile")
}

func batteryNumber(h *Host, field string) (float64, error) {
	switch there, err := Property[bool](h, upower, battery, device+"IsPresent"); {
	case err != nil:
		return 0, err
	case !there:
		return 0, Lacks("battery")
	}
	return Property[float64](h, upower, battery, device+field)
}

var errOneLine = errors.New("enter a single line of text")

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
