package metrics

import (
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"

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
			return "", fmt.Errorf("it goes from %s to %s", c.shown(decimal(c.low)), c.shown(decimal(c.high)))
		}
		return decimal(round(min(c.high, c.low+math.Round((v-c.low)/c.step)*c.step), 3)), nil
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
		row["options"] = c.options
	case "level":
		row["low"], row["high"], row["step"] = c.low, c.high, c.step
	}
	return row
}
