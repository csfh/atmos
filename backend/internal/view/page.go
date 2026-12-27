package view

// Page is one page as it is now.
type Page struct {
	Slug     string    `json:"slug"`
	Sections []Section `json:"sections"`
}

// Section is a titled block of a page.
type Section struct {
	Title string `json:"title"`
	Items []Item `json:"items"`
}
