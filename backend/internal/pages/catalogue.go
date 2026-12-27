package pages

import "github.com/csfh/atmos/backend/internal/view"

// Catalogue is every page, by the groups of a sidebar.
func Catalogue() []view.Group {
	var out []view.Group
	for _, page := range All {
		if len(out) == 0 || out[len(out)-1].Title != string(page.Group) {
			out = append(out, view.Group{Title: string(page.Group)})
		}
		last := &out[len(out)-1]
		last.Pages = append(last.Pages, view.Listing{
			Slug: page.Slug, Label: page.Label, About: page.About, Favorite: CanBeFavorite(page.Slug),
		})
	}
	return out
}
