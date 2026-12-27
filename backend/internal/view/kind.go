package view

// Kind is what an item of a page is.
type Kind string

const (
	Setting Kind = "setting"
	Reading Kind = "reading"
	Press   Kind = "button"
	List    Kind = "list"
	Link    Kind = "link"
	Note    Kind = "note"
	Chart   Kind = "chart"
	Drawing Kind = "drawing"
	// Own is the list of the shortcuts that a window has itself.
	Own Kind = "own"
)
