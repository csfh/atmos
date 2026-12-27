package view

// Sought is what the search of a list finds.
type Sought struct {
	// List is the key of the list, and Query what was typed into its search.
	List  string `json:"list"`
	Query string `json:"query"`
	// Rows are the keys of the rows that it finds, in the order to show them, by the key of their list: it may look
	// through others as well.
	Rows map[string][]string `json:"rows"`
	// Count is how many those are, and Of how many it looks through.
	Count int `json:"count"`
	Of    int `json:"of"`
	// Keys is whether only keys were typed, and no part of a name.
	Keys bool `json:"keys,omitempty"`
	// Says is how much was found, or that nothing was.
	Says string `json:"says"`
}
