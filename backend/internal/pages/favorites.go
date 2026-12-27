package pages

var favoritesPage = Page{
	Slug: "favorites", Group: Overview, Label: "Favorites",
	About: "Pages you added, in your own order.",
	Sections: []Section{
		{"Favorite pages", []Item{
			draw(favorites),
		}},
	},
}
