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

// named is what only has a name, and can't be taken back.
func named(name func(*Host, Args) string) func(*Host, Args) (Effect, error) {
	return func(h *Host, a Args) (Effect, error) { return Effect{Of: name(h, a)}, nil }
}

// given is the name that an action was given for this.
func given(argument string) func(*Host, Args) string {
	return func(_ *Host, a Args) string { return a.Text(argument) }
}

// turned is what an action does that turns a thing on or off, or nothing if it is so already. known is whether it
// can be told how it is now.
func turned(action, of string, now, known bool, a Args) Effect {
	on := a.Flag("on")
	if known && now == on {
		return Effect{}
	}
	return Effect{Of: of, Was: onOrOff(!on), Now: onOrOff(on), Undo: Back(action, a.With("on", !on))}
}

func onOrOff(on bool) string { return either(on, "On", "Off") }

// flips is turned for one that has a row, by the column that names it and the one that says whether it is on.
func flips(action, key, column string, rows func(*Host) ([]Row, error)) func(*Host, Args) (Effect, error) {
	return func(h *Host, a Args) (Effect, error) {
		all, _ := rows(h) // the action itself says what is wrong
		row := rowOf(all, key, a.Text(key))
		now, known := row[column].(bool)
		return turned(action, called(all, key, a.Text(key)), now, known, a), nil
	}
}

// rowOf is the row with this key, or nil.
func rowOf(rows []Row, column, key string) Row {
	for _, row := range rows {
		if row[column] == key {
			return row
		}
	}
	return nil
}
