package pages

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// long is the one value that is a list, and needs the whole width of its row.
const long = "network.dns_servers"

func (i Item) showSetting(m machine.Machine, out *view.Item) {
	of, _ := metric.Named(i.metric())
	now := m.Reading(of.Name)
	out.Hint = first(here(m, of.Name), i.hint)
	out.Whole = of.Name == long
	value := now.Values[""]
	switch {
	case now.State == metric.Pending:
		out.Reading, out.Soon = true, soon(of)
		return
	// Several that lack the same have one line instead. This one keeps what it is for.
	case lacksTouchpad(m, of.Name):
		out.Value, out.Absent = words.Absent("no "+touchpad), true
		return
	case value == nil:
		withoutValue(m, now, out)
		return
	}
	said := words.Value(of, value, m.Home)
	// An old value is shown, and said to be old. That matters more than what else there is to say.
	old := words.Remark(now)
	if of.Kind != metric.KindLevel {
		out.Hint = first(old, moot(m, of.Name), out.Hint)
	}
	switch {
	case of.Write == nil:
		out.Whole = out.Whole && old == ""
		i.showFact(m, of, said, out)
	case of.Kind == metric.KindToggle:
		out.Switch = &view.Switch{On: value == true, Turns: view.Set(of.Name, value != true), Back: view.Set(of.Name, value)}
	case of.Kind == metric.KindLevel:
		waits := waitsFor(m, of.Name)
		out.Slide, out.Waits = slideOf(m, of, i.label, value.(float64)), waits != "" && old == ""
		out.Hint = first(old, waits, moot(m, of.Name), out.Hint)
	case of.Kind == metric.KindChoice:
		out.Pick = pickOf(of, i.label, now)
		if other := setElsewhere(of, now); other != "" && old == "" {
			out.Hint = other
		}
	default:
		i.showText(m, of, value.(string), out)
	}
}

// withoutValue is a setting that has none for now.
func withoutValue(m machine.Machine, now metric.Reading, out *view.Item) {
	// It has a temperature only while it is on, and is as high without one, so that nothing moves.
	if now.Name == "displays.night_light.temperature" && now.State == metric.Unavailable {
		if waits := waitsFor(m, now.Name); waits != "" {
			out.Value, out.Hint, out.Absent = "Off", waits, true
			return
		}
		if m.On("displays.night_light") { // it was just switched on
			out.Reading = true
			return
		}
	}
	out.Absent = true
	if button := starts(now.Mend); button != nil {
		out.Hint = words.Sentence(words.Raised(now.Reason)) + " Asks for your password."
		out.Buttons = []view.Button{*button}
		return
	}
	// What it would do is of no use then, and would take the room of why it can't.
	out.Hint = words.Sentence(first(words.Remark(now), "The Atmos service sent no value"))
}

// setElsewhere is what to say of a choice that isn't one that is offered, such as another layout that Hyprland has.
func setElsewhere(of metric.Metric, now metric.Reading) string {
	value, _ := now.Values[""].(string)
	if len(of.Options) == 0 || slices.Contains(of.Options, value) {
		return ""
	}
	return "Set to “" + value + "” outside Atmos."
}

func pickOf(of metric.Metric, label string, now metric.Reading) *view.Pick {
	value, _ := now.Values[""].(string)
	options := now.Options
	for _, option := range of.Options {
		options = append(options, metric.Option{Value: option, Label: words.Option(of.Name, option)})
	}
	return &view.Pick{
		Now: value, Options: options, Does: view.Set(of.Name, nil), Into: "value", Plain: plain(of.Name, options),
		Fixed: len(of.Options) > 0, Find: words.Several(label),
	}
}

// plain is what stands for an option without an icon. Those of apps always have one, as what runs in a terminal often has
// none, and the menus of one card should look the same.
func plain(setting string, options []metric.Option) string {
	switch icon := func(o metric.Option) bool { return o.Icon != "" }; {
	case setting == "defaults.agent":
		return "agent"
	case strings.HasPrefix(setting, "defaults.") || slices.ContainsFunc(options, icon):
		return "app"
	}
	return ""
}

// soon is the control that a setting will have.
func soon(of metric.Metric) string {
	switch {
	case of.Write == nil:
		return ""
	case of.Folder:
		return "folder"
	case of.Kind == metric.KindToggle:
		return "switch"
	case of.Kind == metric.KindChoice:
		return "pick"
	case of.Kind == metric.KindLevel && of.Unit == metric.Seconds && of.Max > 60:
		return "time"
	case of.Kind == metric.KindLevel:
		return "slide"
	}
	return ""
}
