package view

import (
	"slices"
	"strings"
)

// Between is what stands between two things that a detail says.
const Between = " · "

// Arrow is what stands between what something was and what it is.
const Arrow = " → "

// Detail is one thing, or several of which whole ones are left out where there is no room for all.
type Detail []string

// Details are all of these that say something.
func Details(parts ...string) Detail {
	return slices.DeleteFunc(slices.Clone(parts), func(part string) bool { return part == "" })
}

// And is this, and then what else there is to say, if anything.
func (d Detail) And(more ...string) Detail { return append(slices.Clone(d), Details(more...)...) }

// String is all of it in one line.
func (d Detail) String() string { return strings.Join(d, Between) }
