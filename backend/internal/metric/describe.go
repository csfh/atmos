package metric

// Catalogue describes what a client that wasn't generated from the definitions can read, set and run.
func Catalogue(all []Metric) map[string]any {
	metrics, deeds := make([]any, len(all)), []any{}
	for i, m := range all {
		metrics[i] = m.describe()
	}
	for _, a := range Actions() {
		deeds = append(deeds, a.describe())
	}
	return map[string]any{"metrics": metrics, "actions": deeds}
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
