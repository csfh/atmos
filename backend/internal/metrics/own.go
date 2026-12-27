package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"regexp"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// What somebody chose about Atmos itself: the pages they like best, the problems they know of, and how the window
// shows things.

const (
	favorites      = "atmos.favorites"
	compactSidebar = "atmos.compact_sidebar"
	chartSpan      = "atmos.chart_span"
	listOrders     = "atmos.list_orders"
	ignored        = "diagnostics.ignored"

	usualSpan = "day"
	// formerWindowFile is where an older window kept them, and nobody else could tell.
	formerWindowFile = ".config/atmos/window.json"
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
	Offer(Action{
		Name: "diagnostics.ignore", Takes: []Column{TextColumn("name"), FlagColumn("on")}, Table: "diagnostics.problems",
		Run: ignoreProblem,
		Changes: func(h *Host, a Args) (Effect, error) {
			all, _ := problems(h) // the action itself says what is wrong
			row := rowOf(all, "name", a.Text("name"))
			does := turned("diagnostics.ignore", a.Text("name"), row["ignored"] == true, row != nil, a)
			does.OfCalled = row.Text("title")
			return does, nil
		},
	})
	Offer(Action{Name: "atmos.show_log", Run: func(h *Host, _ Args) (string, error) {
		return "", inTerminal(h, "journalctl --user --pager-end --unit atmosd")
	}})
}

// TakeOver makes settings of what an older window kept in a file of its own, and removes that. One that can't be
// read stays.
func TakeOver(h *Host) error {
	file := h.Home(formerWindowFile)
	text, err := h.Text(file)
	if err != nil || text == "" {
		return err
	}
	had := struct {
		Favorites, Ignored, Turned []string
		Folded                     bool
		Span                       string
	}{Span: usualSpan}
	if err := json.Unmarshal([]byte(text), &had); err != nil {
		return err
	}
	for i, list := range had.Turned {
		if !strings.Contains(list, " ") { // once there were only two orders
			had.Turned[i] = list + " 1"
		}
	}
	if err := errors.Join(
		setOwn(h, favorites, strings.Join(had.Favorites, " "), ""),
		setOwn(h, ignored, strings.Join(had.Ignored, "\n"), ""),
		setOwn(h, listOrders, strings.Join(had.Turned, ", "), ""),
		setOwn(h, compactSidebar, had.Folded, false),
		setOwn(h, chartSpan, strings.ToLower(cmp.Or(had.Span, usualSpan)), usualSpan),
	); err != nil {
		return err
	}
	return h.Edit(file, func(string) (string, error) { return "", nil })
}

func ignoreProblem(h *Host, a Args) (string, error) {
	all, err := problems(h)
	if err != nil {
		return "", err
	}
	problem := rowOf(all, "name", a.Text("name"))
	if problem == nil {
		return "", errors.New("this problem is gone")
	}
	known, err := ignoredProblems(h)
	if err != nil {
		return "", err
	}
	key := problemKey(problem)
	// Whoever wants to hear of a problem again wants that also once it is worse.
	known = slices.DeleteFunc(known, func(had string) bool { return strings.HasPrefix(had, key) })
	if a.Flag("on") {
		known = append(known, key)
	}
	return "", setOwn(h, ignored, strings.Join(known, "\n"), "")
}

func ignoredProblems(h *Host) ([]string, error) {
	text, err := own(h, ignored, "")
	return slices.DeleteFunc(strings.Split(text, "\n"), func(line string) bool { return line == "" }), err
}

// problemKey is what a problem is ignored by. Something else that is wrong with the same thing is another one, and so
// is a disk with next to nothing left, which was only getting full before.
func problemKey(problem Row) string {
	name, reason := problem.Text("name"), problem.Text("reason")
	// Hyprland's complaints that name no file are numbered as they come.
	if place, ok := strings.CutPrefix(name, "Hyprland "); ok {
		if _, err := strconv.Atoi(place); err == nil {
			name = "Hyprland"
		}
	}
	if used, ok := problem["used"].(float64); ok {
		if used >= 99 {
			return name + ": full to the brim"
		}
		return name + ": full"
	}
	return name + ": " + reason
}
