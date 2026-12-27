package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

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
