package view

import "strings"

// Entry is one row of a list, whatever the list is of.
type Entry struct {
	// Key tells it apart in its list.
	Key   string `json:"key"`
	Title string `json:"title"`
	// Apart is what else it is called by, where others of its list have the same title.
	Apart  string `json:"apart,omitempty"`
	Mark   *Mark  `json:"mark,omitempty"`
	Detail Detail `json:"detail,omitempty"`
	// Went is a detail that begins with what was and what is now.
	Went *Went `json:"went,omitempty"`
	// Placed is a detail that begins with a folder, of which the end says the most.
	Placed bool `json:"placed,omitempty"`
	// Explains is a detail that is a sentence, like the hint of a setting, of which all is to be read.
	Explains bool `json:"explains,omitempty"`
	// Code is the part of the detail that is a command.
	Code  string `json:"code,omitempty"`
	Value string `json:"value,omitempty"`
	// Version is whether the value is one. Some look like an address.
	Version bool `json:"version,omitempty"`
	// Newer is what is new about the value, which ends with it, if it is an update.
	Newer string `json:"newer,omitempty"`
	// Amount is how much room or memory it takes, in a column of its own after the value. It is nil if none of the list
	// says, and empty if only this one doesn't.
	Amount *string `json:"amount,omitempty"`
	// Exact is all of what the value says in short.
	Exact string `json:"exact,omitempty"`
	// Keys are shortcuts that do it, any one of them, each written like "Super + Shift + Q".
	Keys []string `json:"keys,omitempty"`
	// Alert is a detail or value that is a problem.
	Alert bool `json:"alert,omitempty"`
	// Level is how full something is, from 0 to 1.
	Level   *float64 `json:"level,omitempty"`
	Switch  *Switch  `json:"switch,omitempty"`
	Slide   *Slide   `json:"slide,omitempty"`
	Picks   []Pick   `json:"picks,omitempty"`
	Buttons []Button `json:"buttons,omitempty"`
	// Asides are what only the menu of its row offers.
	Asides []Button `json:"asides,omitempty"`
	// Moves has it go to another place among those of its list that can be moved, too, with that place from 0 on as the
	// argument "at".
	Moves *Call `json:"moves,omitempty"`
	// Copies is what is of use elsewhere, and has a button that copies it.
	Copies string `json:"copies,omitempty"`
	// Leads is where to look at it or do something about it.
	Leads *Place `json:"leads,omitempty"`
	// Heading stands above it, where it is the first of a group.
	Heading *Entry `json:"heading,omitempty"`
	// For is the row that is there for all of a series that only differs by a number, until somebody searches for one of
	// them. The first of the series has it, and the later ones are Later.
	For   *Entry `json:"for,omitempty"`
	Later bool   `json:"later,omitempty"`
	// Hidden is one whose value may be a password or a key, which isn't shown.
	Hidden bool `json:"hidden,omitempty"`
	// Tells are the keys of more that it says the outcome of: a button may be gone by the time that what it did has
	// failed.
	Tells []string `json:"tells,omitempty"`

	// Weight is what it goes by in the other order of its list.
	Weight float64 `json:"-"`
}

// Went is what something was and what it is.
type Went struct {
	Was string `json:"was"`
	Now string `json:"now"`
}

// Place is a page, or something on it.
type Place struct {
	Page string `json:"page"`
	// Key is of the item on the page, and Entry of the row in it if it is a list.
	Key   string `json:"key,omitempty"`
	Entry string `json:"entry,omitempty"`
	// Setting is one of several that each row has, by its label. Without the row it is that of the first that has it.
	Setting string `json:"setting,omitempty"`
	// Find is what to search for there.
	Find string `json:"find,omitempty"`
}

// Name is what it is called where its row isn't seen.
func (e Entry) Name() string {
	title := e.Title
	// Devices and programs may tell no name. The buttons must still say what they are for.
	if strings.TrimSpace(title) == "" {
		title = "No name"
	}
	if e.Apart == "" {
		return title
	}
	return title + ", " + e.Apart
}
