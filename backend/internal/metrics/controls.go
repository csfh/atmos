package metrics

import (
	"fmt"
	"slices"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// controls are those of one kind of device: a table that says how they are, and an action that sets one.
type controls struct {
	table, action string
	every, within time.Duration
	read          func(*Host) ([]control, error)
}

func (all controls) offer() {
	Register(Table{
		Name: all.table, On: Every(all.every), Key: "id", Within: all.within,
		Columns: []Column{
			TextColumn("id"), TextColumn("device"), TextColumn("title"), TextColumn("control"), TextColumn("label"),
			TextColumn("about").Optional(),
			// "switch", "choice", or "level".
			TextColumn("kind"), TextColumn("value"),
			OptionsColumn("options").Optional(),
			NumberColumn("low", Factor).Optional(), NumberColumn("high", Factor).Optional(), NumberColumn("step", Factor).Optional(),
			TextColumn("unit").Optional(),
			// Why it can't be changed for now.
			TextColumn("locked").Optional(),
			FlagColumn("trial"),
		},
		Read: func(h *Host) ([]Row, error) {
			found, err := all.read(h)
			rows := make([]Row, len(found))
			for i, c := range found {
				rows[i] = c.row()
			}
			return rows, err
		},
	})
	Offer(Action{
		Name: all.action, Takes: []Column{TextColumn("id"), TextColumn("to")}, Table: all.table, Queue: all.table,
		Run: func(h *Host, a Args) (string, error) { return "", all.set(h, a.Text("id"), a.Text("to")) },
		Changes: func(h *Host, a Args) (Effect, error) {
			c, err := all.find(h, a.Text("id"))
			if err != nil {
				return Effect{}, err
			}
			to, err := c.accept(a.Text("to"))
			return Effect{
				Of: c.title + ", " + lowered(c.label), OfCalled: c.title, What: c.label, Was: c.shown(c.now), Now: c.shown(to),
				Undo: Back(all.action, a.With("to", c.now)), Trial: c.trial,
			}, err
		},
	})
}

func (all controls) find(h *Host, id string) (control, error) {
	found, err := all.read(h)
	if i := slices.IndexFunc(found, func(c control) bool { return c.id() == id }); i >= 0 {
		return found[i], nil
	}
	if err != nil {
		return control{}, err
	}
	return control{}, fmt.Errorf("there is no %q. It may have been unplugged", id)
}

func (all controls) set(h *Host, id, value string) error {
	c, err := all.find(h, id)
	if err != nil {
		return err
	}
	to, err := c.accept(value)
	// What it says is too old where it can't be read back.
	if err != nil || c.is(to) && !c.silent {
		return err
	}
	if err := c.write(h, to); err != nil || c.silent {
		return err
	}
	// What sets it doesn't say whether the device took it.
	took := func(h *Host) bool { now, err := all.find(h, id); return err == nil && now.is(to) }
	if !h.Await(4*time.Second, took) {
		return fmt.Errorf("the device didn't accept %s", c.shown(to))
	}
	return nil
}
