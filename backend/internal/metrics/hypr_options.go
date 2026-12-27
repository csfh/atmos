package metrics

import (
	"math"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func hyprToggle(name, option string) Toggle {
	return Toggle{
		Name: name, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { a, err := hyprOption(h, option); return a.flag(), err },
		Write: func(h *Host, on bool) error { return setHyprOption(h, option, on) },
	}
}

func hyprLevel(name, option string, unit Unit, low, high, step float64) Level {
	return Level{
		Name: name, Unit: unit, Min: low, Max: high, Step: step, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (float64, error) { a, err := hyprOption(h, option); return a.number(), err },
		Write: func(h *Host, v float64) error { return setHyprOption(h, option, v) },
	}
}

// hyprAnswer is what getoption says. It uses the field that the option's type has.
type hyprAnswer struct {
	Int   *float64
	Float *float64
	Bool  *bool
	Str   *string
	CSS   *string
	Vec2  []float64
}

func (a hyprAnswer) flag() bool {
	set := func(v float64) bool { return v != 0 }
	return a.Bool != nil && *a.Bool || a.number() != 0 || slices.ContainsFunc(a.Vec2, set)
}

func (a hyprAnswer) number() float64 {
	switch {
	case a.Int != nil:
		return *a.Int
	case a.Float != nil:
		return *a.Float
	case a.CSS != nil: // gaps, by side
		first, _, _ := strings.Cut(*a.CSS, " ")
		v, _ := strconv.ParseFloat(first, 64)
		return v
	}
	return 0
}

func (a hyprAnswer) text() string {
	if a.Str == nil || *a.Str == "[[EMPTY]]" {
		return ""
	}
	return *a.Str
}

// like is the answer as what an option is set to.
func (a hyprAnswer) like(value any) any {
	switch value.(type) {
	case bool:
		return a.flag()
	case float64:
		return math.Round(a.number()*1000) / 1000
	}
	return a.text()
}

// hyprOption reads an option such as general.gaps_in from the running Hyprland.
func hyprOption(h *Host, option string) (hyprAnswer, error) {
	var a hyprAnswer
	err := h.Hyprland("getoption "+strings.ReplaceAll(option, ".", ":"), &a)
	return a, err
}

func setHyprOption(h *Host, option string, value any) error {
	names := strings.Split(option, ".")
	code := luaValue(value)
	for _, name := range slices.Backward(names) {
		code = "{ " + name + " = " + code + " }"
	}
	code = "hl.config(" + code + ")"
	applied := func(h *Host) bool {
		now, err := hyprOption(h, option)
		if err != nil {
			return false
		}
		switch v := value.(type) {
		case bool:
			return now.flag() == v
		case float64:
			return abs(now.number()-v) < 0.005
		default:
			return now.text() == v
		}
	}
	// What it is without Atmos is on its line. Set back to that it needs none, which would only win over what
	// somebody writes in a file of their own later.
	line := hyprLine(h.Fresh(), option)
	_, without, _ := strings.Cut(line, hyprWithout)
	if line == "" {
		if applied(h.Fresh()) {
			return nil
		}
		if now, err := hyprOption(h.Fresh(), option); err == nil {
			without = luaValue(now.like(value))
		}
	} else if without == luaValue(value) {
		if configure(h, option, "", applied) == nil {
			return nil
		}
		without = "" // no longer, so it isn't known
	}
	if without != "" {
		code += hyprWithout + without
	}
	return configure(h, option, code, applied)
}

// hyprChoice is an option of Hyprland that is one of a few numbers or words.
func hyprChoice(name, option string, pairs ...string) Choice {
	number := func(value string) bool { _, err := strconv.Atoi(value); return err == nil }
	numbers := number(pairs[0])
	return Choice{
		Name: name, On: Every(polled), Keep: NoHistory, Find: always(pairs...), Others: true,
		Read: func(h *Host) (string, error) {
			a, err := hyprOption(h, option)
			if numbers {
				return decimal(a.number()), err
			}
			if text := a.text(); text != "" {
				return text, err
			}
			return byDefault, err
		},
		Write: func(h *Host, to string) error {
			if numbers {
				v, err := strconv.ParseFloat(to, 64)
				if err != nil {
					return err
				}
				return setHyprOption(h, option, v)
			}
			if to == byDefault {
				to = ""
			}
			return setHyprOption(h, option, to)
		},
	}
}
