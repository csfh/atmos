package metrics

import (
	"cmp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// say fills a column that may be left out, unless there is nothing to say.
func say(row Row, column, text string) {
	if text != "" {
		row[column] = text
	}
}

// called is the name of the row with this key, or the key when there is none.
func called(rows []Row, column, key string) string {
	return cmp.Or(rowOf(rows, column, key).Text("name"), key)
}

// sortRows orders rows by text columns.
func sortRows(rows []Row, columns ...string) {
	slices.SortFunc(rows, func(a, b Row) int {
		for _, column := range columns {
			x, y := a.Text(column), b.Text(column)
			if c := cmp.Or(cmp.Compare(strings.ToLower(x), strings.ToLower(y)), cmp.Compare(x, y)); c != 0 {
				return c
			}
		}
		return 0
	})
}

// rowOf is the row with this key, or nil.
func rowOf(rows []Row, column, key string) Row {
	for _, row := range rows {
		if row[column] == key {
			return row
		}
	}
	return nil
}
