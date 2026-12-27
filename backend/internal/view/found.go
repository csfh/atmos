package view

// Found is what a search answers: the results in the order to show them, and, when there are none, why. None is what the
// window says instead, and Free says that the keys that were searched for are free, so no shortcut has them.
type Found struct {
	// Asked are the words of it that say what is looked for, to have them stand out. Keys are no words.
	Asked string `json:"asked,omitempty"`
	// Says is how much was found, for who can't see it, and More what to do where there is more than is listed.
	Says string `json:"says,omitempty"`
	More string `json:"more,omitempty"`
	// Reading is a search that has found nothing so far, and still reads what there is.
	Reading bool `json:"reading,omitempty"`
	// Query is what was searched for.
	Query   string   `json:"query"`
	Results []Result `json:"results"`
	// None is only set when there are no results.
	None string `json:"none,omitempty"`
	// Instead is where else to look, where nothing is found.
	Instead *Result `json:"instead,omitempty"`
	// Free is whether the keys asked for are free: nothing has them, and the shortcuts were read to tell.
	Free bool `json:"free,omitempty"`
}
