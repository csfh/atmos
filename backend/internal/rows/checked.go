package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Checked is whether each part works. What Omarchy says of one that does is mostly of no use.
func Checked(m machine.Machine) []view.Entry {
	return each(m, "diagnostics.hardware", func(r metric.Row) view.Entry {
		part, result := r.Text("part"), r.Text("result")
		about := words.Raised(r.Text("about"))
		switch {
		case result == "pass" && (part == "audio-output" || part == "audio-input" || part == "backlight"):
			about = ""
		case result == "pass" && part == "bluetooth":
			about = "Turned on"
		}
		return view.Entry{
			Key: part, Title: partName(part), Detail: view.Details(about),
			Value: checkedResult(result), Alert: result == "fail",
		}
	})
}

// partName is what a part of the machine is called.
func partName(part string) string {
	if name, ok := partNames[part]; ok {
		return name
	}
	return words.Raised(part)
}

var partNames = map[string]string{
	"wifi": "Wi-Fi", "audio-output": "Speakers", "audio-input": "Microphone", "panel": "Built-in display",
	"backlight": "Display brightness",
}

// checkedResult is what a check found.
func checkedResult(result string) string {
	switch result {
	case "pass":
		return "Works"
	case "fail":
		return "Problem found"
	}
	return "Not checked"
}
