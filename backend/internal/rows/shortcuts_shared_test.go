package rows

import (
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

func aShortcut(keys, does string, also ...string) metric.Row {
	return metric.Row{"id": keys, "keys": keys, "does": does, "also": also}
}

func TestTwoShortcutsForTheSameShareARow(t *testing.T) {
	for _, c := range []struct {
		name string
		rows []metric.Row
		want []string
	}{
		{"a third has a row of its own, and so has what does more", []metric.Row{
			aShortcut("Super + W", "Close window"),
			aShortcut("Alt + Tab", "Next window", "Raise it"),
			aShortcut("Super + Q", "Close window"),
			aShortcut("Super + N", "Next window"),
			aShortcut("Super + F4", "Close window"),
		}, []string{
			"Close window: Super + W or Super + Q", "Next window: Alt + Tab", "Next window: Super + N", "Close window: Super + F4",
		}},
		{"what is too long for a line has two", []metric.Row{
			aShortcut("Super + Ctrl + Shift + Space", "Theme menu"),
			aShortcut("Super + Ctrl + V", "Universal clipboard manager"),
			aShortcut("Super + Ctrl + T", "Theme menu"),
			aShortcut("Super + Insert", "Universal clipboard manager"),
		}, []string{
			"Theme menu: Super + Ctrl + Shift + Space or Super + Ctrl + T",
			"Universal clipboard manager: Super + Ctrl + V", "Universal clipboard manager: Super + Insert",
		}},
		{"what was added here can be changed", []metric.Row{
			{"id": "a", "keys": "Super + W", "does": "Close window", "command": "true"},
			aShortcut("Super + Q", "Close window"),
		}, []string{"Close window: Super + W", "Close window: Super + Q"}},
	} {
		t.Run(c.name, func(t *testing.T) {
			m := machinetest.Table(machinetest.MadeUp(), "keys.shortcuts", c.rows...)
			var told []string
			for _, row := range Shortcuts(m) {
				told = append(told, row.Title+": "+strings.Join(row.Keys, " or "))
			}
			if !slices.Equal(told, c.want) {
				t.Errorf("the rows are %q", told)
			}
		})
	}
}
