package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Drives are the disks, with what is on them, how warm they are and how worn.
func Drives(m machine.Machine) []view.Entry {
	return each(m, "disks.drives", func(r metric.Row) view.Entry {
		device, kind := r.Text("device"), r.Text("kind")
		e := view.Entry{
			Key:    device,
			Title:  view.Details(r.Text("model"), device).String(),
			Detail: driveAbout(r),
			Value:  r.Text("health"), Alert: r.Flag("alert"), Mark: view.Device(kind),
		}
		if r.Flag("ejects") {
			e.Buttons = []view.Button{press("Eject", view.Run("disks.eject", view.Args{"device": device}, device))}
		}
		return e
	})
}

// driveAbout is what a drive says below its title: why it is failing, and what it holds, how hot and how worn it is.
func driveAbout(r metric.Row) view.Detail {
	why := words.Raised(r.Text("why"))
	contains := ""
	if holds, _ := r["holds"].([]string); len(holds) > 0 {
		contains = "Contains " + strings.Join(holds, ", ")
	}
	temperature, worn, hours, written := "", "", "", ""
	if v, ok := r["temperature"].(float64); ok {
		temperature = words.Number(metric.Celsius, v)
	}
	if v, ok := r["worn"].(float64); ok {
		worn = words.Number(metric.Percent, v) + " worn"
	}
	if v, ok := r["hours"].(float64); ok {
		hours = words.Span(v*3600) + " of use"
	}
	if v, ok := r["written"].(float64); ok {
		written = words.Whole(words.Storage(v)) + " written"
	}
	size := words.Whole(words.Storage(r.Number("size")))
	return view.Details(why, r.Text("kind"), size, contains, temperature, worn, hours, written)
}
