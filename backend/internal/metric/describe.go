package metric

// Catalogue describes these for a client that wasn't generated from the definitions, by "metrics" and "actions".
func Catalogue(metrics []Metric, actions []Action) map[string][]map[string]any {
	// None are an empty list, and not a missing one.
	out := map[string][]map[string]any{"metrics": {}, "actions": {}}
	for _, m := range metrics {
		out["metrics"] = append(out["metrics"], m.describe())
	}
	for _, a := range actions {
		out["actions"] = append(out["actions"], a.describe())
	}
	return out
}

func (m Metric) describe() map[string]any {
	out := map[string]any{"name": m.Name, "kind": string(m.Kind), "writable": m.Write != nil}
	if m.Unit != (Unit{}) {
		out["unit"] = m.Unit.id
	}
	if m.Options != nil {
		out["options"] = m.Options
	}
	if m.Kind == KindLevel {
		out["min"], out["max"], out["step"] = m.Min, m.Max, m.Step
		if m.Usual != nil {
			out["usual"] = *m.Usual
		}
	}
	if m.Trial {
		out["trial"] = true
	}
	if m.Without != "" {
		out["without"] = m.Without
	}
	if m.Folder {
		out["folder"] = true
	}
	if m.Columns != nil {
		out["columns"], out["key"] = describe(m.Columns), m.Key
	}
	return out
}

func (a Action) describe() map[string]any {
	// What isn't remembered is no change that stays, or one that can't be taken back.
	out := map[string]any{"name": a.Name, "takes": describe(a.Takes), "remembered": a.Changes != nil}
	if a.Table != "" {
		out["table"] = a.Table
	}
	return out
}

func describe(columns []Column) []any {
	all := make([]any, len(columns))
	for i, c := range columns {
		one := map[string]any{"name": c.Name, "holds": c.Holds()}
		if c.unit != (Unit{}) {
			one["unit"] = c.unit.id
		}
		if c.MayBeMissing {
			one["optional"] = true
		}
		all[i] = one
	}
	return all
}
