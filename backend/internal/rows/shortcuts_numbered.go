package rows

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
)

// gather finds the shortcuts that do the same for each of the numbers from 1, with the key of that number: "Switch to
// workspace 1" to "Switch to workspace 10" say no more than one row with all of these keys.
func gather(rows []view.Entry) {
	// Fewer are read as quickly one by one.
	const few = 3
	for _, s := range numbered(rows) {
		if len(s.at) < few {
			continue
		}
		last := len(s.at)
		title := fmt.Sprintf("%s 1–%d", s.what, last)
		row := view.Entry{
			Key: s.held + " " + title, Title: title,
			Keys: []string{fmt.Sprintf("%s + 1–%d", s.held, last%10)},
		}
		for _, i := range s.at {
			rows[i].Later = true
			if strings.HasSuffix(rows[i].Title, " 1") {
				rows[i].For, rows[i].Later = &row, false
			}
		}
	}
}

// series are the rows that do the same for each of the numbers from 1, by the rows at those places.
type series struct {
	what, held string
	at         []int
}

// numbered finds the series of rows, which go on from 1 in order, each with the key of its number.
func numbered(rows []view.Entry) []series {
	var all []series
	for i, row := range rows {
		if len(row.Keys) != 1 || row.Detail.String() != "" {
			continue
		}
		at := strings.LastIndex(row.Title, " ")
		cut := strings.LastIndex(row.Keys[0], " + ")
		if at < 0 || cut < 0 {
			continue
		}
		what, number := row.Title[:at], row.Title[at+1:]
		held, key := row.Keys[0][:cut], row.Keys[0][cut+3:]
		n := 1
		found := slices.IndexFunc(all, func(s series) bool { return s.what == what && s.held == held })
		if found >= 0 {
			n = len(all[found].at) + 1
		}
		// The key for 10 is 0.
		if number != strconv.Itoa(n) || key != strconv.Itoa(n%10) || n > 10 {
			continue
		}
		if found >= 0 {
			all[found].at = append(all[found].at, i)
		} else {
			all = append(all, series{what, held, []int{i}})
		}
	}
	return all
}
