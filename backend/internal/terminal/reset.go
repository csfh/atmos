package terminal

import (
	"cmp"
	"context"
	"slices"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
)

// reset tells what undoing everything would do. It does nothing yet.
func (a Atmosd) reset(ctx context.Context, _ []string) (Printed, error) {
	rows, err := a.rows(ctx, "atmos.reset_plan")
	if err != nil {
		return Printed{}, err
	}
	if len(rows) == 0 {
		return said("There is nothing to reset."), nil
	}
	var steps []string
	for _, r := range rows {
		steps = append(steps, "  "+a.step(r))
	}
	lines := slices.Concat([]string{"This will:", ""}, steps, []string{"", "Recorded history and the installed programs stay."})
	return Printed{Lines: lines, Then: []string{"run", "atmos.reset"}}, nil
}

// step is one of them, such as "set back idle.lock: 15 min → 10 min".
func (a Atmosd) step(r metric.Row) string {
	if file := r.Text("file"); file != "" {
		password := ""
		if r.Flag("password") {
			password = ", which asks for your password"
		}
		return cmp.Or(r.Text("does"), "change") + " " + file + password
	}
	back := "undo"
	if r["was"] != nil && r["now"] != nil {
		back = "set back"
	}
	back += " " + a.told(pages.Back(r))
	if why := r.Text("why_not"); why != "" {
		return "not " + back + " (" + why + ")"
	}
	return back
}
