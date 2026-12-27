package pages

import (
	"github.com/csfh/atmos/backend/internal/view"
)

// ownList is the key of the list of the window's own shortcuts, which no table has.
const ownList = "list own"

// listKey is the key of the list that shows this table, on every page that has it.
func listKey(table string) string { return "list " + table }

// chartKey is the key of the chart of this metric.
func chartKey(metric string) string { return "chart " + metric }

// key tells an item apart on its page.
func (i Item) key() string {
	switch i.kind {
	case view.Press:
		return i.run.call().Key
	case view.List:
		return listKey(i.metrics[0])
	case view.Own:
		return ownList
	case view.Link:
		return "open-" + i.page
	case view.Note:
		letters := []rune(i.label)
		return "note " + string(letters[:min(24, len(letters))])
	case view.Chart:
		return chartKey(i.metrics[0])
	case view.Drawing:
		return "draw " + string(i.drawing)
	}
	return i.metrics[0]
}

// Key tells the item apart on its page. It is the same key that a client is sent for it.
func (i Item) Key() string { return i.key() }
