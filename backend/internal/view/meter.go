package view

// Meter is how full something is.
type Meter struct {
	Label string `json:"label"`
	// Level is from 0 to 1.
	Level float64 `json:"level"`
	// Charge is one that is better the fuller it is, and Draining one that is running down.
	Charge   bool `json:"charge,omitempty"`
	Draining bool `json:"draining,omitempty"`
}
