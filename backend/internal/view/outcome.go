package view

// Outcome is what to say of something that was asked for, once it is over.
type Outcome struct {
	Says string `json:"says,omitempty"`
	// Short is one of which something couldn't be done.
	Short bool `json:"short,omitempty"`
	// At is where that is which was changed, and Of what it is called.
	At *Place `json:"at,omitempty"`
	Of string `json:"of,omitempty"`
	// Back undoes it, if anything can.
	Back *Call `json:"back,omitempty"`
	// Elsewhere is what to say while its page isn't open. On it, everybody sees what has happened.
	Elsewhere string `json:"elsewhere,omitempty"`
	// Added is the row that a list has got, and Heard says that to who can't see it.
	Added *Place `json:"added,omitempty"`
	Heard string `json:"heard,omitempty"`
	// Next is what to ask then: nothing was done yet.
	Next *Button `json:"next,omitempty"`
}
