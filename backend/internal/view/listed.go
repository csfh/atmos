package view

// Listed is what there is to know of a list besides its rows.
type Listed struct {
	// None is said when there are no rows.
	None string `json:"none,omitempty"`
	// Filled is how something comes to be in it, for a list that its page is there for.
	Filled string `json:"filled,omitempty"`
	// Well is one that is good news when it is empty.
	Well bool `json:"well,omitempty"`
	// Find is what can be searched for in it.
	Find string `json:"find,omitempty"`
	// Along is the key of the list whose search looks through this one, too.
	Along  string   `json:"along,omitempty"`
	Holds  string   `json:"holds,omitempty"`
	Orders []string `json:"orders,omitempty"`
	Heads  *Heads   `json:"heads,omitempty"`
	// Long is one that has thousands, always in the order of their names.
	Long bool `json:"long,omitempty"`
	// Restless is one whose rows change places every few seconds.
	Restless bool `json:"restless,omitempty"`
	// Cards is one whose rows have settings of their own, each the same.
	Cards bool `json:"cards,omitempty"`
}

// Heads are what the rows of a list are, and what is in the columns beside them.
type Heads struct {
	Rows     string `json:"rows"`
	Value    string `json:"value,omitempty"`
	Amount   string `json:"amount,omitempty"`
	Switches string `json:"switches,omitempty"`
}

// Searched is how long a list is before it gets its search field.
const Searched = 10
