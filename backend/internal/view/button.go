package view

// Button is something that can be done.
type Button struct {
	Label string `json:"label"`
	// Does is what a press asks atmosd for, once Asks is answered and File is chosen.
	Does *Call   `json:"does,omitempty"`
	Asks *Dialog `json:"asks,omitempty"`
	File *File   `json:"file,omitempty"`
	// Copies is what a press copies instead, to use it elsewhere.
	Copies string `json:"copies,omitempty"`
	// Danger is one that takes something away.
	Danger bool `json:"danger,omitempty"`
	// Waits is what to do first. Until then it can't be pressed.
	Waits string `json:"waits,omitempty"`
	// Meanwhile is what to do while it works, one after the other, if that is more than wait.
	Meanwhile []Stage `json:"meanwhile,omitempty"`
}

// Stage is what to say of something under way from so many seconds after it began.
type Stage struct {
	After float64 `json:"after"`
	Says  string  `json:"says"`
}
