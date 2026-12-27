package view

// Frame is what a window shows around its pages, whichever of them is open.
type Frame struct {
	// Attention are the pages that need some.
	Attention map[string]Attention `json:"attention"`
	// Undo and Redo are the changes that would be next, by name. They are empty where there is nothing to undo, and while
	// something is on trial, which has a way back of its own.
	Undo string `json:"undo"`
	Redo string `json:"redo"`
	// Trials are changes that are undone unless somebody keeps them, the one with the least time left first.
	Trials []Trial `json:"trials"`
	// Favorites are pages, in their order.
	Favorites []string `json:"favorites"`
	Look      Look     `json:"look"`
	Kept      Kept     `json:"kept"`
}

// Attention is how many things on a page need some, and that in words.
type Attention struct {
	Count int    `json:"count"`
	Says  string `json:"says"`
}

// Trial is a change that is undone by itself unless somebody keeps it.
type Trial struct {
	ID string `json:"id"`
	// Asks is the question whether to keep it, and Change from what to what it went.
	Asks   string `json:"asks"`
	Change string `json:"change,omitempty"`
	// Heard is the change for who hears it, and Name what the buttons are about.
	Heard string `json:"heard,omitempty"`
	Name  string `json:"name"`
	// Until is when it is undone, in milliseconds.
	Until float64 `json:"until"`
	// Made is where it was changed.
	Made Place `json:"made"`
	Keep Call  `json:"keep"`
	Undo Call  `json:"undo"`
}

// Look is how the desktop looks, for a window to look like it. What isn't known yet is nil.
type Look struct {
	// Colors are those of the theme, by name.
	Colors   map[string]string `json:"colors,omitempty"`
	TextSize *float64          `json:"text_size,omitempty"`
	// Rounding is how round the corners of windows are.
	Rounding *float64 `json:"rounding,omitempty"`
	// Still is a desktop without motion, and Contrast one with more of it.
	Still    bool `json:"still,omitempty"`
	Contrast bool `json:"contrast,omitempty"`
}

// Kept is how a window was left, which the next one shows again, and whether history is recorded meanwhile.
type Kept struct {
	// Compact is a sidebar with only icons.
	Compact *bool `json:"compact,omitempty"`
	// Span is how far back charts go.
	Span string `json:"span,omitempty"`
	// Orders are the lists that are sorted another way, each with the place of its order.
	Orders    map[string]int `json:"orders,omitempty"`
	Recording *bool          `json:"recording,omitempty"`
}
