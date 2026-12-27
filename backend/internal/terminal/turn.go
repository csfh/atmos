package terminal

import (
	"context"

	"github.com/csfh/atmos/backend/internal/metric"
)

// turn undoes a change, makes it again or keeps it: this one, or the next if none is named. `atmos undo 4`.
func turn(how func(*metric.Engine, string) (metric.Done, error)) func(Atmosd, context.Context, []string) (Printed, error) {
	return func(a Atmosd, _ context.Context, given []string) (Printed, error) {
		id := ""
		if len(given) > 0 {
			id = given[0]
		}
		done, err := how(a.Engine, id)
		if err != nil {
			return Printed{}, err
		}
		return a.done(done), nil
	}
}
