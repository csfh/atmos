package metric

import (
	"slices"
	"strings"
)

// Missed are settings that couldn't be changed among others that could, all for the same reason.
type Missed struct {
	Names  []string `json:"names"`
	Reason string   `json:"reason"`
}

type misses []Missed

func (m *misses) add(name string, err error) {
	reason := strings.TrimRight(Why(err), ".")
	i := slices.IndexFunc(*m, func(one Missed) bool { return one.Reason == reason })
	if i < 0 {
		i = len(*m)
		*m = append(*m, Missed{Reason: reason})
	}
	(*m)[i].Names = append((*m)[i].Names, name)
}

// Miss is for an action that changes several settings, and couldn't change this one. It is told beside what the
// action says.
func (h *Host) Miss(name string, err error) { h.missed.add(name, err) }

// WouldChange is for an action that only tells which settings it would change.
func (h *Host) WouldChange(names []string) { h.would = names }

// Told is what was noted so.
func (h *Host) Told() (missed []Missed, would []string) { return h.missed, h.would }
