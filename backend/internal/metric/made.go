package metric

import (
	"cmp"
	"fmt"
	"slices"
	"strings"
	"time"
)

// made is one change.
type made struct {
	id int64
	// At is when it was made, in Unix milliseconds, and Turn is when it was made, undone or made again last.
	At   int64 `json:"at"`
	Turn int64 `json:"turn"`
	// Name is the setting or the action, and Of is which of several things that changed. Item is that thing as the
	// action takes it. It is left out where it might be a secret.
	Name string `json:"name"`
	Of   string `json:"of,omitempty"`
	Item string `json:"item,omitempty"`
	// OfCalled and What are those of the Effect.
	OfCalled string `json:"of_called,omitempty"`
	What     string `json:"what,omitempty"`
	// Was and Now are missing where that can't be said. A setting has its value here, and what that is called
	// where it was chosen, if that is something else: a headset that is unplugged can't be asked any more.
	Was       *string `json:"was,omitempty"`
	Now       *string `json:"now,omitempty"`
	WasCalled string  `json:"was_called,omitempty"`
	NowCalled string  `json:"now_called,omitempty"`
	// Settings are those that an action changed.
	Settings []string `json:"settings,omitempty"`
	Undo     []Step   `json:"undo,omitempty"`
	Redo     []Step   `json:"redo,omitempty"`
	Undone   bool     `json:"undone,omitempty"`
	// Trial is that it has to be kept each time that it is made. Until is when it is taken back, or 0.
	Trial bool  `json:"trial,omitempty"`
	Until int64 `json:"until,omitempty"`

	secret bool
	timer  *time.Timer
}

// states is whether it goes from one state to another, which can be joined with the next one.
func (c *made) states() bool {
	return c.Was != nil && c.Now != nil && len(c.Undo) == 1 && len(c.Redo) == 1
}

func (c *made) same(other *made) bool { return c.Name == other.Name && c.Of == other.Of }

func byTurn(a, b *made) int { return cmp.Compare(a.Turn, b.Turn) }

// things are the settings that it changed, or the one thing that an action changed.
func (c *made) things() []string {
	if c.Settings != nil {
		return c.Settings
	}
	return []string{strings.TrimSpace(c.Name + " " + c.Of)}
}

// made is the change of a setting. was is nil when that couldn't be read.
func (m Metric) made(was, now any, options []Option) *made {
	text := func(v any) *string { s := fmt.Sprint(v); return &s }
	c := &made{Name: m.Name, Now: text(now), NowCalled: m.called(now, options), Redo: []Step{{Name: m.Name, Value: now}}}
	if was != nil {
		c.Was, c.WasCalled, c.Undo, c.Trial = text(was), m.called(was, options), []Step{{Name: m.Name, Value: was}}, bool(m.Trial)
	}
	return c
}

// called is what a value is called where it is chosen, or "" where it goes by itself. What isn't offered any more may
// still have a name.
func (m Metric) called(v any, options []Option) string {
	value := fmt.Sprint(v)
	label := value
	if i := slices.IndexFunc(options, func(o Option) bool { return o.Value == v }); i >= 0 {
		label = options[i].Label
	} else if m.Called != nil {
		label = m.Called(value)
	}
	if label == value {
		return ""
	}
	return label
}

// made is the change that an action made, or nil if that was none.
func (does Effect) made(a Action, args Args) *made {
	nothing := does.Of == "" && does.Now == "" && does.Undo == nil
	if nothing || does.Was == does.Now && does.Was != "" {
		return nil
	}
	c := &made{
		Name: a.Name, Of: does.Of, OfCalled: does.OfCalled, What: does.What,
		Redo: []Step{{Name: a.Name, With: args}}, Trial: does.Trial, secret: does.Secret,
	}
	if does.Of != "" && len(a.Takes) > 0 {
		if item := args.Text(a.Takes[0].Name); !does.Secret || item == does.Of {
			c.Item = item
		}
	}
	if does.Was != "" {
		c.Was = &does.Was
	}
	if does.Now != "" {
		c.Now = &does.Now
	}
	if does.Called != nil {
		c.WasCalled, c.NowCalled = does.Called(does.Was), does.Called(does.Now)
	}
	if does.Undo != nil {
		c.Undo = []Step{*does.Undo}
	}
	return c
}

// madeOf is a change of several settings at once, by how they were before and are after it.
func (e *Engine) madeOf(a Action, does Effect, before, after map[string]any) *made {
	c := &made{Name: a.Name, Of: does.Of}
	for _, name := range does.Settings {
		was, known := before[name]
		now, still := after[name]
		if known && still && was != now {
			c.Settings = append(c.Settings, name)
			c.Undo = append(c.Undo, Step{Name: name, Value: was})
			c.Redo = append(c.Redo, Step{Name: name, Value: now})
			c.Trial = c.Trial || bool(e.metrics[name].Trial)
		}
	}
	if c.Settings == nil {
		return nil
	}
	return c
}
