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
	// Between is for changes that both ends together say more of than Effect.Called does of each. It gets the words
	// that the Effect had, and returns those to tell it in. Changes that follow each other at once become one, so its
	// ends are only known as it is told.
	Between func(was, now string, words Words) Words
	// Table is the one that has a row for each of the things that it changes, if there is one.
	Table string
	// Queue is the same for actions that wait for each other, as what turns something on and what turns it off
	// must. Without one an action waits only for itself.
	Queue string
	// Unsettles is what the names of the metrics begin with that say something wrong while it runs.
	Unsettles string
}

// Words are what people read of a change: what of the thing changed, and what it went from and to. Each is "" where the
// action or the value says it already.
type Words struct{ What, Was, Now string }

// Effect is what an action changes.
type Effect struct {
	// Of is which of several things it is. No other has the same.
	Of string
	// OfCalled is what people call that, and What is what of it changes, where the action alone doesn't say. Both are
	// left out where Of and the action tell it all.
	OfCalled, What string
	// Was and Now are how that was and is to be, for one that goes from one state to another. Those of the same
	// thing are then one change when they follow each other at once, as when a slider is dragged.
	Was, Now string
	// Called is what people call these, where that is something else.
	Called func(string) string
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
	// Former is what an action needs besides to have it all as it was. It gets this from Host.Former, and no client
	// can give it.
	Former string `json:"former,omitempty"`
}

func (s Step) is(other Step) bool {
	return s.Name == other.Name && s.Value == other.Value && s.Former == other.Former && maps.Equal(s.With, other.With)
}

// Back is a step that takes back what another action, or the same, did.
func Back(action string, with Args) *Step { return &Step{Name: action, With: with} }

// Args is what an action is given, checked against Takes.
type Args = Row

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
		if c.holds > text {
			return fmt.Errorf("%s is not a number, a flag or text", c.Name)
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
			return nil, Misasked(fmt.Errorf("%s takes no %s", a.Name, name))
		}
	}
	return out, nil
}

// queue is what it waits in line for.
func (a Action) queue() string { return cmp.Or(a.Queue, a.Name) }
