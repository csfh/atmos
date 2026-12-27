package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Reminders are what is to come, the next one first: when it is, and how long until then.
func Reminders(m machine.Machine) []view.Entry {
	return each(m, "notifications.reminders", func(r metric.Row) view.Entry {
		unit, message := r.Text("unit"), r.Text("message")
		cancel := view.Run("notifications.cancel_reminder",
			view.Args{"unit": unit, "message": message, "at": r.Number("at")}, unit)
		return view.Entry{
			Key: unit, Title: message,
			Detail:  view.Details("At "+r.Text("clock"), "in "+words.Duration(r.Number("left"))),
			Buttons: []view.Button{press("Cancel", cancel)},
		}
	})
}
