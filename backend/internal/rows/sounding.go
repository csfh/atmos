package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Sounding is what plays sound now, each as loud as it is by itself: the volume of the machine is on top of that.
func Sounding(m machine.Machine) []view.Entry {
	return each(m, "audio.programs", func(r metric.Row) view.Entry {
		name, volume := r.Text("name"), r.Number("volume")
		return view.Entry{
			Key: name, Title: name, Mark: view.App(r.Text("icon")),
			Slide: &view.Slide{
				Name: "Volume of " + name, Value: &volume, Scale: scale("audio.volume"),
				Does: view.Run("audio.set_program_volume", view.Args{"program": name}, name), Into: "volume",
				Mute: flips("Mute", r.Flag("muted"), func(on bool) view.Call {
					return view.Run("audio.mute_program", view.Args{"program": name, "on": on}, name)
				}),
			},
		}
	})
}
