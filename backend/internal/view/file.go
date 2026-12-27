package view

// File is what to choose with the desktop's own dialog before a button does what it is for. It is what files.choose
// takes. The path goes where Into says: an argument, or the value of a setting if that is "value".
type File struct {
	// Kind is "open", "save" or "folder".
	Kind  string `json:"kind"`
	Title string `json:"title"`
	// Endings are those that a file to open may have. Any will do if there are none.
	Endings []string `json:"endings,omitempty"`
	// Name is suggested for a file to save.
	Name string `json:"name,omitempty"`
	// From is the folder to begin in.
	From string `json:"from,omitempty"`
	Into string `json:"into"`
}
