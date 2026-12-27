package view

// Switch is something that is on or off.
type Switch struct {
	// Label is what it is for.
	Label string `json:"label,omitempty"`
	On    bool   `json:"on"`
	// Turns is what to ask atmosd for to have it the other way, and Back what undoes that.
	Turns Call `json:"turns"`
	Back  Call `json:"back"`
	// Asks is asked before it is turned off, where that does more than anybody would think.
	Asks *Dialog `json:"asks,omitempty"`
	// Waits is what to do first. Until then it can't be flipped.
	Waits string `json:"waits,omitempty"`
}
