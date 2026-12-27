package view

// Group is a cluster of pages in a sidebar.
type Group struct {
	Title string    `json:"title"`
	Pages []Listing `json:"pages"`
}

// Listing is a page where only its name is shown.
type Listing struct {
	Slug  string `json:"slug"`
	Label string `json:"label"`
	About string `json:"about"`
	// Favorite is one that can be a favorite.
	Favorite bool `json:"favorite,omitempty"`
}
