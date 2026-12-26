package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "atmos.trials", On: Trials, Key: "name",
		Columns: []Column{TextColumn("name"), NumberColumn("until", Moment), TextColumn("change").Optional()},
		Read:    (*Host).Trials,
	})
	Register(Table{
		Name: "atmos.changes", On: Log, Key: "id",
		Columns: []Column{
			TextColumn("id"), NumberColumn("at", Moment), TextColumn("when").Optional(), TextColumn("name"),
			TextColumn("was").Optional(), TextColumn("now"),
			// What they were called where they were chosen, if that is something else.
			TextColumn("was_called").Optional(), TextColumn("now_called").Optional(),
			// Whether atmos.undo can take it back.
			FlagColumn("undo").Optional(),
		},
		Read: changeLog,
	})
	Offer(Action{Name: "atmos.undo", Takes: []Column{TextColumn("id")}, Run: func(h *Host, a Args) (string, error) {
		return "", h.Revert(a.Text("id"))
	}})
	// It lists what it would do, and asks.
	Offer(Action{Name: "atmos.reset", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "atmos reset")
	}})
}

// changeLog is the log, with the date and time of each on the clock of this machine.
func changeLog(h *Host) ([]Row, error) {
	rows, err := h.Log()
	dated(h, rows)
	return rows, err
}

// dated adds to each row when it was.
func dated(h *Host, rows []Row) {
	zone := timeZone(h)
	for _, row := range rows {
		row["when"] = time.UnixMilli(int64(row["at"].(float64))).In(zone).Format("Mon 2 Jan 2006, 15:04")
	}
}

// timeZone is that of this machine. atmosd runs for weeks and keeps the one it was started in, so it is read each time.
func timeZone(h *Host) *time.Location {
	if data, err := h.File("/etc/localtime"); err == nil {
		if local, err := time.LoadLocationFromTZData("Local", data); err == nil {
			return local
		}
	}
	return time.UTC
}

// switched is what was switched, for the log.
func switched(what string, a Args) string {
	if a.Flag("on") {
		return what + ": On"
	}
	return what + ": Off"
}

// switchedBack is what undoes switching something on or off.
func switchedBack(_ *Host, a Args) Args { return a.With("on", !a.Flag("on")) }
