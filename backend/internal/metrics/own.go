package metrics

import (
	"encoding/json"
	"errors"
	"regexp"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// What somebody chose about Atmos itself: the pages they like best, and the problems they know of.

const (
	favorites = "atmos.favorites"
	ignored   = "diagnostics.ignored"
	// windowFile is what the window remembers. An older one kept these there, and nobody else could tell.
	windowFile = ".config/atmos/window.json"
)

// pageNames are as in `atmos sound`, with a space between two.
var pageNames = regexp.MustCompile(`^([a-z-]+( [a-z-]+)*)?$`)

func init() {
	Register(Text{
		Name: favorites, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (string, error) { return kept(h, favorites, "favorites", " ") },
		Check: func(pages string) error {
			if !pageNames.MatchString(pages) {
				return errors.New("favorites are names of pages, such as sound, with a space between two")
			}
			return nil
		},
		Write: func(h *Host, pages string) error { return setOwn(h, favorites, &pages, nil) },
	})
	Offer(Action{
		Name: "diagnostics.ignore", Takes: []Column{TextColumn("name"), FlagColumn("on")}, Table: "diagnostics.problems",
		Run: ignoreProblem, Changes: flips("diagnostics.ignore", "name", "ignored", problems),
	})
}

// kept is a text that is there once somebody has set it, also if to nothing. Until then it is what the window had.
func kept(h *Host, name, before, between string) (string, error) {
	if text, err := own[*string](h, name, nil); err != nil || text != nil {
		if text == nil {
			return "", err
		}
		return *text, nil
	}
	var had map[string]json.RawMessage
	var all []string
	if text, err := h.Text(h.Home(windowFile)); err == nil && json.Unmarshal([]byte(text), &had) == nil {
		_ = json.Unmarshal(had[before], &all)
	}
	return strings.Join(all, between), nil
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
	text := strings.Join(known, "\n")
	return "", setOwn(h, ignored, &text, nil)
}

func ignoredProblems(h *Host) ([]string, error) {
	text, err := kept(h, ignored, "ignored", "\n")
	return slices.DeleteFunc(strings.Split(text, "\n"), func(line string) bool { return line == "" }), err
}

// problemKey is what a problem is ignored by. Something else that is wrong with the same thing is another one, and so
// is a disk with next to nothing left, which was only getting full before.
func problemKey(problem Row) string {
	name, reason := problem["name"].(string), problem["reason"].(string)
	// Hyprland's complaints that name no file are numbered as they come.
	if place, ok := strings.CutPrefix(name, "Hyprland "); ok {
		if _, err := strconv.Atoi(place); err == nil {
			name = "Hyprland"
		}
	}
	if used, ok := strings.CutSuffix(reason, " % full"); ok {
		if percent, _ := strconv.ParseFloat(used, 64); percent >= 99 {
			return name + ": full to the brim"
		}
		return name + ": full"
	}
	return name + ": " + reason
}
