package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "atmos.changes", On: Log, Key: "id",
		Columns: []Column{
			TextColumn("id"), NumberColumn("at", Moment), TextColumn("when").Optional(),
			// The setting or the action, which of several things that changed, and that thing as the action takes it.
			TextColumn("name"), TextColumn("of").Optional(), TextColumn("item").Optional(),
			// What people call that thing, if that is something else, and what of it changed.
			TextColumn("of_called").Optional(), TextColumn("what").Optional(),
			TextColumn("was").Optional(), TextColumn("now").Optional(),
			// What they were called where they were chosen, if that is something else.
			TextColumn("was_called").Optional(), TextColumn("now_called").Optional(),
			// Those that an action changed.
			ListColumn("settings").Optional(),
			// Whether it was undone, and what can be done with it. "undo" or "redo" is next for the one that is
			// undone or made again when nobody says which.
			FlagColumn("undone").Optional(), FlagColumn("undo").Optional(), FlagColumn("redo").Optional(), TextColumn("next").Optional(),
			// When it is undone unless somebody keeps it.
			NumberColumn("until", Moment).Optional(),
		},
		Read: func(h *Host) ([]Row, error) {
			rows, err := h.Journal()
			dated(h, rows)
			return rows, err
		},
	})
}

// dated adds to each row when it was.
func dated(h *Host, rows []Row) {
	zone := timeZone(h)
	for _, row := range rows {
		row["when"] = time.UnixMilli(int64(row.Number("at"))).In(zone).Format("Mon 2 Jan 2006, 15:04")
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
