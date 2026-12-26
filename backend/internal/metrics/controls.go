package metrics

import (
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// control is one thing that can be set on one of several devices, such as the zoom of a webcam. What a device has,
// and how far it goes, is only known once it is asked. So these are rows of a table, not settings of their own.
type control struct {
	// device tells it apart, and stays the same when it is plugged in again. title is what people call it.
	device, title string
	// name is that of the control, and label is what people call that.
	name, label string
	// about says more, below the label. locked is why it can't be changed for now.
	about, locked string
	// now is its value: a number, an option, or "on" or "off".
	now string
	// options makes it a choice, and high more than low a number. Else it is a switch.
	options         []Option
	low, high, step float64
	// unit stands after a number: "%", or " W" with the space it needs.
	unit string
	// trial takes it back unless somebody keeps it.
	trial bool
	// silent is that it can't be read back, as the device is busy or gone right after.
	silent bool
	write  func(h *Host, to string) error
}

// id names it for the action that sets it. No device has a space in its name.
func (c control) id() string { return strings.ReplaceAll(c.device, " ", "_") + " " + c.name }

func (c control) kind() string {
	switch {
	case c.options != nil:
		return "choice"
	case c.high > c.low:
		return "level"
	}
	return "switch"
}

// shown is a value for people.
func (c control) shown(value string) string {
	switch c.kind() {
	case "choice":
		for _, o := range c.options {
			if o.Value == value {
				return o.Label
			}
		}
		return value
	case "level":
		return value + c.unit
	}
	return map[string]string{"on": "On", "off": "Off"}[value]
}

// accept is the value as the device takes it, or why it can't have it.
func (c control) accept(to string) (string, error) {
	if c.locked != "" {
		return "", errors.New(c.locked)
	}
	switch c.kind() {
	case "choice":
		if !slices.ContainsFunc(c.options, func(o Option) bool { return o.Value == to }) {
			var all []string
			for _, o := range c.options {
				all = append(all, o.Value)
			}
			return "", fmt.Errorf("%q is not one of the choices: %s", to, strings.Join(all, ", "))
		}
		return to, nil
	case "level":
		v, err := strconv.ParseFloat(to, 64)
		if err != nil || math.IsNaN(v) {
			return "", fmt.Errorf("%q is not a number", to)
		}
		if v < c.low || v > c.high {
			return "", fmt.Errorf("it goes from %s to %s", c.shown(luaValue(c.low)), c.shown(luaValue(c.high)))
		}
		return luaValue(round(min(c.high, c.low+math.Round((v-c.low)/c.step)*c.step), 3)), nil
	}
	if to != "on" && to != "off" {
		return "", errors.New("it takes on or off")
	}
	return to, nil
}

// is whether it has a value, as near as the device can have it.
func (c control) is(value string) bool {
	if c.kind() == "level" {
		a, err1 := strconv.ParseFloat(c.now, 64)
		b, err2 := strconv.ParseFloat(value, 64)
		return err1 == nil && err2 == nil && abs(a-b) <= c.step/2+1e-6
	}
	return c.now == value
}

func (c control) row() Row {
	row := Row{
		"id": c.id(), "device": c.device, "title": c.title, "control": c.name, "label": c.label, "kind": c.kind(), "value": c.now,
		"trial": c.trial,
	}
	for column, text := range map[string]string{"about": c.about, "locked": c.locked, "unit": c.unit} {
		if text != "" {
			row[column] = text
		}
	}
	switch c.kind() {
	case "choice":
		lines := make([]string, len(c.options))
		for i, o := range c.options {
			lines[i] = o.Value + "\t" + o.Label
		}
		row["options"] = strings.Join(lines, "\n")
	case "level":
		row["low"], row["high"], row["step"] = c.low, c.high, c.step
	}
	return row
}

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
			// Of a choice, one on each line: its value, a tab, and what it is called.
			TextColumn("options").Optional(),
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
	find := func(h *Host, a Args) (control, error) {
		found, err := all.read(h)
		if i := slices.IndexFunc(found, func(c control) bool { return c.id() == a.Text("id") }); i >= 0 {
			return found[i], nil
		}
		if err != nil {
			return control{}, err
		}
		return control{}, fmt.Errorf("there is no %q. It may have been unplugged", a.Text("id"))
	}
	Offer(Action{
		Name: all.action, Takes: []Column{TextColumn("id"), TextColumn("to")}, Each: "id", Of: all.table, Queue: all.table,
		Run: func(h *Host, a Args) (string, error) {
			c, err := find(h, a)
			if err != nil {
				return "", err
			}
			to, err := c.accept(a.Text("to"))
			if err != nil || c.is(to) {
				return "", err
			}
			if err := c.write(h, to); err != nil || c.silent || h.Pretending() {
				return "", err
			}
			// What sets it doesn't say whether the device took it.
			for deadline := time.Now().Add(4 * time.Second); ; time.Sleep(150 * time.Millisecond) {
				if now, err := find(h.Fresh(), a); err == nil && now.is(to) {
					return "", nil
				}
				if time.Now().After(deadline) {
					return "", fmt.Errorf("the device didn't accept %s", c.shown(to))
				}
			}
		},
		Logs: func(h *Host, a Args) string {
			c, err := find(h, a)
			if err != nil {
				return a.Text("id")
			}
			to, err := c.accept(a.Text("to"))
			if err != nil {
				to = a.Text("to")
			}
			return fmt.Sprintf("%s, %s: %s → %s", c.title, lowered(c.label), c.shown(c.now), c.shown(to))
		},
		Back: func(h *Host, a Args) Args {
			c, err := find(h, a)
			if err != nil {
				return nil
			}
			return a.With("to", c.now)
		},
		Undo: func(h *Host, a Args) (func(*Host) error, error) {
			c, err := find(h, a)
			if err != nil || !c.trial {
				return nil, err
			}
			return func(h *Host) error {
				// It may have never changed. Then there is no need to bother the device again.
				if now, err := find(h, a); err == nil && now.is(c.now) && !c.silent {
					return nil
				}
				return c.write(h, c.now)
			}, nil
		},
	})
}

// lowered is a label inside of a sentence. A name such as Wi-Fi or DNS stays as it is.
func lowered(label string) string {
	first, _, _ := strings.Cut(label, " ")
	if rest := first[min(1, len(first)):]; rest != strings.ToLower(rest) {
		return label
	}
	return strings.ToLower(label[:min(1, len(label))]) + label[min(1, len(label)):]
}

// options makes them from pairs of a value and what it is called.
func options(pairs ...string) []Option {
	var out []Option
	for pair := range slices.Chunk(pairs, 2) {
		out = append(out, Option{Value: pair[0], Label: pair[1]})
	}
	return out
}

// always is Find for options that are the same on every machine.
func always(pairs ...string) func(*Host) ([]Option, error) {
	return func(*Host) ([]Option, error) { return options(pairs...), nil }
}

// withOption adds what is set now, if it isn't offered.
func withOption(all []Option, value, label string) []Option {
	if slices.ContainsFunc(all, func(o Option) bool { return o.Value == value }) {
		return all
	}
	return append(all, Option{Value: value, Label: label})
}
