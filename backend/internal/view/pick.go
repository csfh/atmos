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
}
