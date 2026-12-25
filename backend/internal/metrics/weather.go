package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	barWeather = "omarchy.weather"
	// weatherFile holds the place that the weather is for. It is written by omarchy-weather-location, and
	// by the weather on the bar when somebody types a place there.
	weatherFile = ".local/state/omarchy/settings/weather.json"
)

func init() {
	Register(Text{
		Name: "bar.weather_location", On: Files(5*time.Second, weatherFile, shellConfig), Keep: NoHistory,
		Read: weatherLocation,
		// Without one Omarchy goes by where the internet connection seems to be.
		Check: func(place string) error {
			if place == "" {
				return nil
			}
			if err := oneLine(place); err != nil {
				return err
			}
			if strings.HasPrefix(place, "-") || len(place) > 100 {
				return errors.New("a place can have up to 100 characters, and can't begin with a dash")
			}
			return nil
		},
		Write: func(h *Host, place string) error {
			if place == "" {
				return h.Run("omarchy-weather-location", "--clear")
			}
			return h.Run("omarchy-weather-location", "--set", place)
		},
	})
	Register(Choice{
		Name: "bar.weather_units", Options: weatherUnits, On: configFile, Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			weather, err := weatherOnBar(h)
			if err != nil {
				return "", err
			}
			var unit string
			_ = json.Unmarshal(weather.Settings["unit"], &unit)
			// The weather takes whatever else is there for none.
			if unit = strings.ToLower(strings.TrimSpace(unit)); slices.Contains(weatherUnits, unit) {
				return unit, nil
			}
			return weatherUnits[0], nil
		},
		Write: func(h *Host, unit string) error {
			if unit == weatherUnits[0] {
				unit = ""
			}
			return h.Run("omarchy-bar", "set", barWeather, "unit", unit)
		},
	})
}

var weatherUnits = []string{"automatic", "metric", "imperial"}

func weatherOnBar(h *Host) (placed, error) {
	there, err := onBar(h)
	if err != nil {
		return placed{}, err
	}
	i := slices.IndexFunc(there, func(w placed) bool { return w.ID == barWeather })
	if i < 0 {
		return placed{}, Absent("the weather isn't on the bar")
	}
	return there[i], nil
}

// weatherLocation is the place that somebody chose, or "".
func weatherLocation(h *Host) (string, error) {
	if _, err := weatherOnBar(h); err != nil {
		return "", err
	}
	text, err := h.Text(h.Home(weatherFile))
	if err != nil {
		return "", err
	}
	var place struct {
		Name                any
		Latitude, Longitude *float64
	}
	// Omarchy takes a file that it can't read for none as well.
	if json.Unmarshal([]byte(text), &place) != nil {
		return "", nil
	}
	name, _ := place.Name.(string)
	if name = strings.TrimSpace(name); name == "" && place.Latitude != nil && place.Longitude != nil {
		return fmt.Sprintf("%v,%v", *place.Latitude, *place.Longitude), nil
	}
	return name, nil
}
