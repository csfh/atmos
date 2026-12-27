package metric

import (
	"cmp"
	"errors"
	"fmt"
	"maps"
	"slices"
	"sort"
)

// Action is something to do that has no value of its own, such as pairing a device. Takes is what
// it needs to know. Run returns what to tell the user, or "" when it speaks for itself.
type Action struct {
	Name  string
	Takes []Column
	Run   func(*Host, Args) (string, error)
	// Changes is for an action that changes something to stay. It looks before Run, and an error of its keeps
	// that from happening. Without one, nothing is remembered and there is nothing to undo.
	Changes func(*Host, Args) (Effect, error)
	// Table is the one that has a row for each of the things that it changes, if there is one.
	Table string
	// Queue is the same for actions that wait for each other, as what turns something on and what turns it off
	// must. Without one an action waits only for itself.
	Queue string
}

// Effect is what an action changes.
type Effect struct {
	// Of is which of several things it is, as people call it.
	Of string
	// Was and Now are how that was and is to be, for one that goes from one state to another. Those of the same
	// thing are then one change when they follow each other at once, as when a slider is dragged.
	Was, Now string
	// Undo has it as it was, or is nil when nothing can.
	Undo *Step
	// Settings are those that may change, for an action that is many changes in one. They are undone together.
	Settings []string
	// Trial is for what could leave the screen unusable. See Trial.
	Trial bool
	// Secret is that Undo, or what the action is given, must not be written to disk.
	Secret bool
}

// Step is one thing to do: a setting and the value that it gets, or an action and what that is given.
type Step struct {
	Name  string `json:"name"`
	Value any    `json:"value,omitempty"`
	With  Args   `json:"with,omitempty"`
}

func (s Step) is(other Step) bool {
	return s.Name == other.Name && s.Value == other.Value && maps.Equal(s.With, other.With)
}

// Back is a step that takes back what another action, or the same, did.
func Back(action string, with Args) *Step { return &Step{Name: action, With: with} }

// Args is what an action is given, checked against Takes.
type Args Row

// Text, Number and Flag are arguments by name, or empty for one that was left out.
func (a Args) Text(name string) string    { v, _ := a[name].(string); return v }
func (a Args) Number(name string) float64 { v, _ := a[name].(float64); return v }
func (a Args) Flag(name string) bool      { v, _ := a[name].(bool); return v }

// With is a copy of what an action was given, with another value for one argument.
func (a Args) With(name string, value any) Args {
	out := maps.Clone(a)
	out[name] = value
	return out
}

var actions = map[string]Action{}

// Offer adds an action. It panics on a bad one, so atmosd can't start with it.
func Offer(a Action) {
	err := a.check()
	if _, taken := actions[a.Name]; err == nil && taken {
		err = errors.New("offered twice")
	}
	if err != nil {
		panic(fmt.Errorf("action %q: %w", a.Name, err))
	}
	actions[a.Name] = a
}

// Actions returns the actions by name.
func Actions() []Action {
	out := slices.Collect(maps.Values(actions))
	sort.Slice(out, func(i, j int) bool { return out[i].Name < out[j].Name })
	return out
}

// Remembered is whether what an action does is in the list of changes.
func Remembered(name string) bool { return actions[name].Changes != nil }

func (a Action) check() error {
	names := make([]string, len(a.Takes))
	for i, c := range a.Takes {
		names[i] = c.Name
		if !validColumn.MatchString(c.Name) {
			return fmt.Errorf("an argument is lower-case words, not %q", c.Name)
		}
	}
	switch {
	case !validName.MatchString(a.Name):
		return errors.New("a name is lower-case words joined by dots, such as bluetooth.pair")
	case a.Run == nil:
		return errors.New("no callback")
	case repeats(names):
		return errors.New("two arguments have the same name")
	}
	return nil
}

// accept checks what a client gave.
func (a Action) accept(given Args) (Args, error) {
	out := Args{}
	for _, c := range a.Takes {
		v, ok := given[c.Name]
		if !ok {
			if c.MayBeMissing {
				continue
			}
			return nil, About(c.Name, fmt.Errorf("%s needs %s", a.Name, c.Name))
		}
		if err := c.holds.verify(v); err != nil {
			return nil, About(c.Name, fmt.Errorf("%s is %w", c.Name, err))
		}
		out[c.Name] = v
	}
	for name := range given {
		if _, known := out[name]; !known {
			return nil, fmt.Errorf("%s takes no %s", a.Name, name)
		}
	}
	return out, nil
}

// queue is what it waits in line for.
func (a Action) queue() string { return cmp.Or(a.Queue, a.Name) }
