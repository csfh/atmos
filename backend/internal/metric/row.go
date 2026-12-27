package metric

import "maps"

// Row is one item of a Table by column name.
type Row map[string]any

// Text, Number and Flag are what is in a column, or empty where nothing is.
func (r Row) Text(column string) string { v, _ := r[column].(string); return v }

func (r Row) Number(column string) float64 { v, _ := r[column].(float64); return v }

func (r Row) Flag(column string) bool { v, _ := r[column].(bool); return v }

// With is a copy with something else in one column.
func (r Row) With(column string, value any) Row {
	out := maps.Clone(r)
	out[column] = value
	return out
}
