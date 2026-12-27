package terminal

import "context"

// log is what was changed, the latest first, with the number that each is undone by.
func (a Atmosd) log(ctx context.Context, _ []string) (Printed, error) {
	rows, err := a.rows(ctx, "atmos.changes")
	if err != nil {
		return Printed{}, err
	}
	if len(rows) == 0 {
		return said("Nothing was changed yet."), nil
	}
	var out Printed
	for _, r := range rows {
		out.Lines = append(out.Lines, r.Text("id")+"\t"+r.Text("when")+"\t"+a.change(r))
	}
	return out, nil
}
