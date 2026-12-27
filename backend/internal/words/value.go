package words

import (
	"fmt"
	"strconv"

	"github.com/csfh/atmos/backend/internal/metric"
)

// unset is what an empty text is called where it means something.
var unset = map[string]string{
	"accounts.git_name": "Not set", "accounts.git_email": "Not set",
	"bar.weather_location": "Automatic", "film.audio_languages": "Automatic", "film.subtitle_languages": "Automatic",
}

// Value is one of a metric, as people read it. Paths are written from the home folder.
func Value(m metric.Metric, v any, home string) string {
	switch v := v.(type) {
	case float64:
		return number(m, v)
	case bool:
		return flag(m.Name, v)
	case string:
		return text(m, v, home)
	}
	return ""
}

func number(m metric.Metric, v float64) string {
	switch {
	case m.Kind == metric.KindLevel:
		return FormatOf(m).Write(v)
	case m.Name == "system.load":
		return fmt.Sprintf("%.2f", v) // as uptime has it, and as wide with every reading
	case m.Unit == metric.Unit{}:
		return strconv.FormatFloat(v, 'f', -1, 64)
	}
	return Number(m.Unit, v)
}

func flag(name string, on bool) string {
	switch {
	case name == "capture.recording" && on:
		return "Recording"
	case name == "capture.recording":
		return "Not recording"
	case on:
		return "On"
	}
	return "Off"
}

func text(m metric.Metric, v, home string) string {
	switch {
	case v == "":
		return unset[m.Name]
	case m.Folder, m.Name == "accounts.picture":
		return Path(v, home)
	case m.Name == "system.channel":
		name, _ := Channel(v)
		return name
	case len(m.Options) > 0:
		return Option(m.Name, v)
	}
	return v
}
