package view

// Dialog is what is asked before a button does what it is for.
type Dialog struct {
	Title  string  `json:"title"`
	Body   string  `json:"body,omitempty"`
	Fields []Field `json:"fields,omitempty"`
	// Button is what says yes.
	Button string `json:"button"`
	// Danger is something that takes something away.
	Danger bool `json:"danger,omitempty"`

	// Of is what the name of its row is the name of, for the title: "Remove Firefox?" would be about the browser, and not
	// "the shortcut for" it.
	Of string `json:"-"`
}
