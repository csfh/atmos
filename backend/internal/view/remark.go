package view

// Remark is what there is to say of a list besides its rows, such as why it couldn't be read.
type Remark struct {
	Says string `json:"says"`
	// Why is the reason in it, as a button says it that failed for the same one. Brief is to be said instead of all of it
	// where one just has.
	Why   string `json:"why,omitempty"`
	Brief string `json:"brief,omitempty"`
}
