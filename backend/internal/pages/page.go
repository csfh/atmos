package pages

// Page is one page of the window.
type Page struct {
	// Slug is its name on the command line, and Label its title.
	Slug  string
	Group Group
	Label string
	// About is what it is for.
	About    string
	Sections []Section
}

// Section is a titled block of a page.
type Section struct {
	Title string
	Items []Item
}

// Named is the page with this slug, if there is one.
func Named(slug string) (Page, bool) {
	for _, page := range All {
		if page.Slug == slug {
			return page, true
		}
	}
	return Page{}, false
}

// items are all that a page holds, in order.
func (p Page) items(yield func(Item) bool) {
	for _, section := range p.Sections {
		for _, item := range section.Items {
			if !yield(item) {
				return
			}
		}
	}
}
