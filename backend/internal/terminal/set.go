package terminal

import (
	"context"
	"errors"
	"fmt"

	"github.com/csfh/atmos/backend/internal/metric"
)

// set changes a setting: `atmos set idle.lock 600`.
func (a Atmosd) set(_ context.Context, given []string) (Printed, error) {
	if len(given) != 2 {
		return Printed{}, metric.Misasked(errors.New("say what and to what, such as `atmos set idle.lock 600`"))
	}
	name, typed := given[0], given[1]
	m, err := a.named(name)
	if err != nil {
		return Printed{}, err
	}
	value, err := any(typed), error(nil)
	switch m.Kind {
	case metric.KindToggle:
		value, err = flag(typed)
	case metric.KindLevel:
		value, err = number(typed)
	}
	if err != nil {
		return Printed{}, metric.Misasked(fmt.Errorf("%s is %w", name, err))
	}
	done, err := a.Engine.Set(name, value)
	if err != nil {
		return Printed{}, err
	}
	if done.Change == nil && done.Said == "" {
		return said(name + " was that already."), nil
	}
	return a.done(done), nil
}
