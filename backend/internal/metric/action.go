package metric

import (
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
	// Undo is for an action that could leave the screen unusable. It looks at how things are
	// before Run and returns what puts them back, which happens unless somebody keeps the change.
	Undo func(*Host, Args) (func(*Host) error, error)
	// Each is the argument that says which of several things is changed, such as a display. Each of
	// them is on trial by itself: what puts one back does nothing for another.
	Each string
	// Logs is for an action that changes something to stay. It says to what, for the log of changes,
	// and looks before Run. Never let it tell what is secret: the log is a plain file.
	Logs func(*Host, Args) string
	// Back is what to give the same action to have it as it was, looked up before Run, or nil if that isn't known.
	// It is kept in the log, so it must not tell what is secret either. Logs has to say from what to what, as in
	// `Dell: 1 → 2`, or that something is on or off, as in `Firefox: On`.
	Back func(*Host, Args) Args
	// Of is the table that says how the things are that it changes, if there is one: each has a row there.
	Of string
	// Queue is the same for actions that wait for each other, as what turns something on and what turns it off
	// must. Without one an action waits only for itself.
	Queue string
}

// Args is what an action is given, checked against Takes.
type Args Row

func (a Args) Text(name string) string    { v, _ := a[name].(string); return v }
func (a Args) Number(name string) float64 { v, _ := a[name].(float64); return v }
func (a Args) Flag(name string) bool      { v, _ := a[name].(bool); return v }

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

// With is a copy of what an action was given, with another value for one argument.
func (a Args) With(name string, value any) Args {
	out := maps.Clone(a)
	out[name] = value
	return out
}

// trial is what a change to one thing is called while it is on trial.
func (a Action) trial(given Args) string {
	if a.Each == "" {
		return a.Name
	}
	return a.Name + " " + given.Text(a.Each)
}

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
	case a.Back != nil && a.Logs == nil:
		return errors.New("what can be taken back has to be in the log")
	case a.Each != "" && !slices.Contains(names, a.Each):
		return fmt.Errorf("it takes no %s", a.Each)
	}
	return nil
}

// accept checks what a client gave.
func (a Action) accept(given map[string]any) (Args, error) {
	out := Args{}
	for _, c := range a.Takes {
		v, ok := given[c.Name]
		if !ok {
			if c.MayBeMissing {
				continue
			}
			return nil, fmt.Errorf("%s needs %s", a.Name, c.Name)
		}
		if err := c.holds.verify(v); err != nil {
			return nil, fmt.Errorf("%s is %w", c.Name, err)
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
