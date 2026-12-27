package terminal

import (
	"context"
	"encoding/json"
	"maps"
	"slices"
	"strconv"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// get are live readings, all of them if none is named: `atmos get cpu.usage`.
func (a Atmosd) get(ctx context.Context, names []string) (Printed, error) {
	if len(names) == 0 {
		for _, m := range a.Metrics {
			names = append(names, m.Name)
		}
	}
	readings, err := a.read(ctx, names...)
	if err != nil {
		return Printed{}, err
	}
	var out Printed
	for _, r := range readings {
		lines, err := a.reading(r)
		if err != nil {
			return Printed{}, err
		}
		out.Lines = append(out.Lines, lines...)
	}
	return out, nil
}

// reading has a line for each value: the name, its item if there are several, and the value. A row of a table is JSON,
// for programs.
func (a Atmosd) reading(r metric.Reading) ([]string, error) {
	if r.State != metric.OK {
		return []string{r.Name + "\t" + string(r.State) + ": " + r.Reason}, nil
	}
	m, err := a.named(r.Name)
	if err != nil {
		return nil, err
	}
	if m.Columns == nil {
		var lines []string
		for _, key := range slices.SortedFunc(maps.Keys(r.Values), byNumber) {
			lines = append(lines, r.Name+"\t"+item(key)+words.Value(m, r.Values[key], a.Home))
		}
		return lines, nil
	}
	if len(r.Rows) == 0 {
		return []string{r.Name + "\tnone"}, nil
	}
	var lines []string
	for _, row := range r.Rows {
		written, err := json.Marshal(row)
		if err != nil {
			return nil, err
		}
		lines = append(lines, r.Name+"\t"+string(written))
	}
	return lines, nil
}

// item is which of several a value is of, before it.
func item(key string) string {
	if key == "" {
		return ""
	}
	return key + "\t"
}

// byNumber sorts keys that are numbers as such: as text, 10 comes before 2.
func byNumber(a, b string) int {
	x, notX := strconv.Atoi(a)
	y, notY := strconv.Atoi(b)
	switch {
	case notX == nil && notY == nil:
		return x - y
	case notX == nil:
		return -1
	case notY == nil:
		return 1
	case a < b:
		return -1
	}
	return 1
}
