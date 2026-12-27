package view

// Service is what a window tells of atmosd while that is there, and what can be done with it.
type Service struct {
	Title string `json:"title"`
	About string `json:"about"`
	// Record is whether history is recorded, also while no window is open, and Hint says that. It is nil until that is
	// known.
	Record *Switch `json:"record,omitempty"`
	Hint   string  `json:"hint,omitempty"`
	// Log shows what it said lately.
	Log Button `json:"log"`
}
