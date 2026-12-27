package pages

import (
	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// showReading is a reading with the buttons that change it, as far as there are any now.
func (i Item) showReading(m machine.Machine, out *view.Item) {
	now := m.Reading(i.metric())
	offered := i.offered(m)
	if now.State == metric.Pending || len(offered) == 0 && now.Values[""] == nil {
		i.showSetting(m, out)
		return
	}
	of, _ := metric.Named(now.Name)
	out.Hint = first(words.Remark(now), i.hint)
	if value := now.Values[""]; value != nil {
		out.Value = words.Value(of, value, m.Home)
		if of.Name == "capture.recording" && value == true {
			if time, known := m.Number("capture.recording_time"); known {
				out.Value += " · " + words.Clock(time)
			}
		}
	}
	if of.Name == "accounts.picture" {
		file, _ := now.Values[""].(string)
		out.Picture = &file
	}
	for _, b := range offered {
		out.Buttons = append(out.Buttons, b.button())
	}
	if of.Name == "system.restart_needed" {
		out.Alert, _ = drawings.RestartDue(m)
	}
}
