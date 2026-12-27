package terminal

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

// run does something: `atmos run hooks.set path=theme-set on=off`.
func (a Atmosd) run(_ context.Context, given []string) (Printed, error) {
	if len(given) == 0 {
		return Printed{}, metric.Misasked(errors.New("say what, such as `atmos run audio.test`"))
	}
	all := metric.Actions()
	at := slices.IndexFunc(all, func(action metric.Action) bool { return action.Name == given[0] })
	if at < 0 {
		return Printed{}, metric.Misasked(errors.New("there is no action called " + given[0] + ". See `atmos list`"))
	}
	args, err := arguments(all[at], given[1:])
	if err != nil {
		return Printed{}, metric.Misasked(err)
	}
	done, err := a.Engine.Do(given[0], args)
	if err != nil {
		return Printed{}, err
	}
	return a.done(done), nil
}

// arguments are those given as NAME=VALUE, each as what it holds.
func arguments(action metric.Action, given []string) (metric.Args, error) {
	args := metric.Args{}
	for _, one := range given {
		name, typed, ok := strings.Cut(one, "=")
		if !ok {
			return nil, errors.New("`" + one + "` is not NAME=VALUE")
		}
		at := slices.IndexFunc(action.Takes, func(c metric.Column) bool { return c.Name == name })
		if at < 0 {
			return nil, takesNo(action, name)
		}
		value, err := any(typed), error(nil)
		switch action.Takes[at].Holds() {
		case "flag":
			value, err = flag(typed)
		case "number":
			value, err = number(typed)
		}
		if err != nil {
			return nil, fmt.Errorf("%s is %w", name, err)
		}
		args[name] = value
	}
	return args, nil
}

// takesNo says what an action does take.
func takesNo(action metric.Action, name string) error {
	if len(action.Takes) == 0 {
		return errors.New(action.Name + " takes nothing")
	}
	var names []string
	for _, c := range action.Takes {
		names = append(names, c.Name)
	}
	return errors.New(action.Name + " takes no " + name + ", only " + strings.Join(names, ", "))
}
