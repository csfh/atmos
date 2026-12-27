package view

// Outcome is what to say of something that was asked for, once it is over.
type Outcome struct {
	Says string `json:"says,omitempty"`
	// Short is one of which something couldn't be done.
	Short bool `json:"short,omitempty"`
	// Page is where the change is that was undone or made again, and Of what was changed.
	Page string `json:"page,omitempty"`
	Of   string `json:"of,omitempty"`
}
