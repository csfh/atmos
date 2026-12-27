package metrics

import (
	"errors"
	"regexp"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// What somebody chose about Atmos itself: the pages they like best, the problems they know of, and how the window
// shows things.

const (
	favorites      = "atmos.favorites"
	compactSidebar = "atmos.compact_sidebar"
	chartSpan      = "atmos.chart_span"
	listOrders     = "atmos.list_orders"

	usualSpan = "day"
)

var (
	// pageNames are as in `atmos sound`, with a space between two.
	pageNames = regexp.MustCompile(`^([a-z-]+( [a-z-]+)*)?$`)
	// orders are lists by the name of their table, each with which of its orders it is in, counted from 0.
	orders = regexp.MustCompile(`^([a-z0-9_.]+ \d+(, [a-z0-9_.]+ \d+)*)?$`)
)

func init() {
	ownText := func(name string, shape *regexp.Regexp, what string) {
		Register(Text{
			Name: name, On: Every(polled), Keep: NoHistory,
			Read: func(h *Host) (string, error) { return own(h, name, "") },
			Check: func(text string) error {
				if !shape.MatchString(text) {
					return errors.New(what)
				}
				return nil
			},
			Write: func(h *Host, text string) error { return setOwn(h, name, text, "") },
		})
	}
	ownText(favorites, pageNames, "favorites are names of pages, such as sound, with a space between two")
	ownText(listOrders, orders, "orders are lists with a number, such as software.packages 1, with a comma between two")
	Register(Toggle{
		Name: compactSidebar, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return own(h, compactSidebar, false) },
		Write: func(h *Host, on bool) error { return setOwn(h, compactSidebar, on, false) },
	})
	Register(Choice{
		Name: chartSpan, Options: []string{"hour", usualSpan, "month"}, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return own(h, chartSpan, usualSpan) },
		Write: func(h *Host, span string) error { return setOwn(h, chartSpan, span, usualSpan) },
	})
	Offer(Action{Name: "atmos.show_log", Run: func(h *Host, _ Args) (string, error) {
		return "", inTerminal(h, "journalctl --user --pager-end --unit atmosd")
	}})
}
