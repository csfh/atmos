package metrics

import (
	"errors"
	"fmt"
	"regexp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// hyprsunset, which tints the screen, does so by the clock on its own, if its file says when and it runs from
// login on. Omarchy tells people to write these lines by hand.
const (
	sunsetFile = ".config/hypr/hyprsunset.conf"
	sunsetUnit = "hyprsunset.service"
	sunsetOn   = ".config/systemd/user/graphical-session.target.wants/" + sunsetUnit
	noSchedule = "never"
	// morning is when it ends unless the file says so. Omarchy's does, and says the same.
	morning = "07:00"
)

var (
	ourSunset = regexp.MustCompile(`(?ms)^# atmos:night-light\n.*?^# atmos:night-light end\n`)
	sunsets   = regexp.MustCompile(`(?ms)^[ \t]*profile[ \t]*\{(.*?)\}`)
	sunsetKey = regexp.MustCompile(`(?m)^[ \t]*(\w+)[ \t]*=[ \t]*([^#\n]*?)[ \t]*(?:#.*)?$`)
)

// sunset is one time of the day in the file, and what the screen is like from then on.
type sunset struct {
	at   string // 07:00
	warm bool
}

func sunsetsIn(text string) (all []sunset) {
	for _, profile := range sunsets.FindAllStringSubmatch(text, -1) {
		var one sunset
		for _, set := range sunsetKey.FindAllStringSubmatch(profile[1], -1) {
			switch set[1] {
			case "time":
				if at, err := time.Parse("15:04", set[2]); err == nil {
					one.at = at.Format("15:04")
				}
			case "temperature":
				one.warm = true
			}
		}
		if one.at != "" {
			all = append(all, one)
		}
	}
	return all
}

// endOf is when what starts then ends: at the next time that isn't warm.
func endOf(start string, all []sunset) string {
	end, next := "", ""
	for _, one := range all {
		if one.warm {
			continue
		}
		if one.at > start && (end == "" || one.at < end) {
			end = one.at
		}
		if next == "" || one.at < next {
			next = one.at
		}
	}
	switch {
	case end != "":
		return end
	case next != "":
		return next
	}
	return morning
}

// sunsetPlan is what the file says beside what Atmos wrote, and when that starts, if it is there.
func sunsetPlan(h *Host) (others []sunset, start string, err error) {
	if !h.Has("hyprsunset") {
		return nil, "", Absent("hyprsunset is not installed")
	}
	text, err := h.Text(h.Home(sunsetFile))
	if err != nil {
		return nil, "", err
	}
	others = sunsetsIn(ourSunset.ReplaceAllString(text, ""))
	for _, one := range others {
		if one.warm {
			return nil, "", Absent("set in your own configuration")
		}
	}
	for _, one := range sunsetsIn(ourSunset.FindString(text)) {
		if one.warm {
			start = one.at
		}
	}
	return others, start, nil
}

func init() {
	Register(Choice{
		Name: "displays.night_light_schedule", On: Files(5*time.Second, sunsetFile, sunsetOn), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			others, own, err := sunsetPlan(h)
			options := []Option{{Value: noSchedule, Label: "Never"}}
			for hour := 17; hour < 24; hour++ {
				start := fmt.Sprintf("%d:00", hour)
				options = append(options, Option{Value: start, Label: start + " to " + endOf(start, others)})
				if own == start {
					own = ""
				}
			}
			if own != "" { // Somebody wrote another time there.
				options = append(options, Option{Value: own, Label: own + " to " + endOf(own, others)})
			}
			return options, err
		},
		Read: func(h *Host) (string, error) {
			_, start, err := sunsetPlan(h)
			if start == "" || !h.Exists(h.Home(sunsetOn)) {
				start = noSchedule
			}
			return start, err
		},
		Write: scheduleNightLight,
	})
}

var sunsetWarmth = regexp.MustCompile(`(?m)^(    temperature = )\d+$`)

// scheduleWarmth has a schedule of ours go on with the color that somebody chose. hyprsunset reads its file only
// as it starts, and to start it again would take the tint off the screen for a moment: it counts from the next
// login on.
func scheduleWarmth(h *Host, kelvin float64) error {
	return h.Edit(h.Home(sunsetFile), func(text string) (string, error) {
		return ourSunset.ReplaceAllStringFunc(text, func(ours string) string {
			return sunsetWarmth.ReplaceAllString(ours, fmt.Sprintf("${1}%.0f", kelvin))
		}), nil
	})
}

var clockTime = regexp.MustCompile(`^([01]?\d|2[0-3]):[0-5]\d$`)

func scheduleNightLight(h *Host, start string) error {
	if start != noSchedule && !clockTime.MatchString(start) { // what is offered can't always be told
		return fmt.Errorf("%q isn't a time", start)
	}
	others, _, err := sunsetPlan(h)
	if err != nil {
		return err
	}
	// As warm as somebody made it, if it is on. Omarchy's switch makes it that warm, too.
	warmth := 4000.0
	if light, err := nightLight(h); err == nil && light.Enabled && light.Temperature != nil {
		warmth = *light.Temperature
	}
	err = h.Edit(h.Home(sunsetFile), func(text string) (string, error) {
		text = ourSunset.ReplaceAllString(text, "")
		if start == noSchedule {
			return text, nil
		}
		if text != "" && !strings.HasSuffix(text, "\n") {
			text += "\n"
		}
		text += "# atmos:night-light\n"
		if len(others) == 0 {
			text += "profile {\n    time = " + morning + "\n    identity = true\n}\n"
		}
		return text + fmt.Sprintf("profile {\n    time = %s\n    temperature = %.0f\n}\n# atmos:night-light end\n", start, warmth), nil
	})
	if err != nil {
		return err
	}
	set := "enable"
	if start == noSchedule {
		set = "disable"
	}
	if err := h.Run("systemctl", "--user", set, "--quiet", sunsetUnit); err != nil {
		return errors.New("night light couldn't be set to start at login")
	}
	return h.Run("omarchy-restart-hyprsunset")
}
