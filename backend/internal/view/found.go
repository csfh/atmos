package view

// Found is what a search answers: the results in the order to show them, and, when there are none, why. None is what the
// window says instead, and Free says that the keys that were searched for are free, so no shortcut has them.
type Found struct {
	// Query is what was searched for.
	Query   string   `json:"query"`
	Results []Result `json:"results"`
	// None is only set when there are no results.
	None string `json:"none,omitempty"`
	// Free is whether the keys asked for are free: nothing has them, and the shortcuts were read to tell.
	Free bool `json:"free,omitempty"`
}
