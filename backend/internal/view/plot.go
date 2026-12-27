package view

// Plot is how a metric went over a while.
type Plot struct {
	Metric string `json:"metric"`
	// From and To are when it begins and ends, and Step how long one of its points stands for, all in milliseconds.
	From int64 `json:"from"`
	To   int64 `json:"to"`
	Step int64 `json:"step"`
	// Ago is where it begins in words, and Half the time in the middle.
	Ago  string `json:"ago"`
	Half string `json:"half"`
	// Blank is why there is nothing to see, if so.
	Blank string `json:"blank,omitempty"`
	// Which says which lines there are, if there would be more.
	Which string `json:"which,omitempty"`
	// Top is the highest value that there is room for. Ticks are that and half of it in words.
	Top   float64  `json:"top"`
	Ticks []string `json:"ticks,omitempty"`
	Lines []Line   `json:"lines,omitempty"`
}

// Line is one of a plot. A time that wasn't recorded has no point.
type Line struct {
	Name   string   `json:"name"`
	Points []Sample `json:"points"`
}

// Sample is what a metric was for one step.
type Sample struct {
	// At is when that began, in milliseconds.
	At      int64   `json:"at"`
	Average float64 `json:"average"`
	Highest float64 `json:"highest"`
	// Says is the average in words, and Peak the highest, which only a lone line tells.
	Says string `json:"says"`
	Peak string `json:"peak,omitempty"`
}
