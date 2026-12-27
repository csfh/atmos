package metrics

import (
	"errors"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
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

const ignored = "diagnostics.ignored"
