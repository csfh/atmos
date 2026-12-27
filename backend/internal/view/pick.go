package view

import "github.com/csfh/atmos/backend/internal/metric"

// Pick is a menu of things to choose from.
type Pick struct {
	// Label is empty where the row is called what it chooses.
	Label   string          `json:"label,omitempty"`
	Now     string          `json:"now"`
	Options []metric.Option `json:"options"`
	// Does is what choosing one asks atmosd for, with its value as the argument Into, unless Other has another call for
	// that value.
	Does  Call            `json:"does"`
	Into  string          `json:"into"`
	Other map[string]Call `json:"other,omitempty"`
	// File is what to choose after that.
	File *File `json:"file,omitempty"`
	// Plain is what to draw for an option that has no icon, where the others have: "app" or "agent".
	Plain string `json:"plain,omitempty"`
	// Fixed is one with the same options on every machine. What it offers doesn't come and go.
	Fixed bool `json:"fixed,omitempty"`
}

// Options are those of a menu that a search finds.
type Options struct {
	Options []metric.Option `json:"options"`
	// Says is how many there are, for who can't see it.
	Says string `json:"says"`
}
