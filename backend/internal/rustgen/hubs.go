package rustgen

import (
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// hubsSource is every page as the window knows it: by its name and what it is called. What is on it comes from atmosd.
func hubsSource() string {
	groups := pages.Catalogue()
	var all []view.Listing
	for _, group := range groups {
		all = append(all, group.Pages...)
	}
	var f file
	f.put("//! The pages, in the order and groups of the sidebar.")
	f.put("")
	f.put("// Generated from backend/internal/pages by `just build`. Do not edit.")
	f.put("")
	f.put("/// A page.")
	f.put("#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Default)]")
	f.put("pub enum Hub {")
	f.put("    #[default]")
	for _, page := range all {
		f.put("    %s,", camel(page.Slug))
	}
	f.put("}")
	f.put("")
	f.put("impl Hub {")
	f.put("    pub const ALL: &'static [Hub] = &[")
	for _, page := range all {
		f.put("        Hub::%s,", camel(page.Slug))
	}
	f.put("    ];")
	f.put("")
	f.put("    /// The groups of the sidebar, each with its pages.")
	f.put("    pub const GROUPS: &'static [(&'static str, &'static [Hub])] = &[")
	for _, group := range groups {
		f.put("        (%q, &[", group.Title)
		for _, page := range group.Pages {
			f.put("            Hub::%s,", camel(page.Slug))
		}
		f.put("        ]),")
	}
	f.put("    ];")
	f.put("")
	f.put("    /// The one with this name.")
	f.put("    pub fn from_slug(slug: &str) -> Option<Hub> {")
	f.put("        let lower = slug.trim().to_ascii_lowercase();")
	f.put("        Hub::ALL.iter().copied().find(|page| page.slug() == lower)")
	f.put("    }")
	f.ofHub(all, "What it is called on the command line and by atmosd.", "slug", func(page view.Listing) string { return page.Slug })
	f.ofHub(all, "", "label", func(page view.Listing) string { return page.Label })
	f.ofHub(all, "What it is for.", "about", func(page view.Listing) string { return page.About })
	f.put("")
	f.put("    /// Whether it can be a favorite.")
	f.put("    pub fn can_be_favorite(self) -> bool {")
	f.put("        !matches!(")
	f.put("            self,")
	or := "Hub::"
	for _, page := range all {
		if !page.Favorite {
			f.put("            %s%s", or, camel(page.Slug))
			or = "    | Hub::"
		}
	}
	f.put("        )")
	f.put("    }")
	f.put("}")
	return f.String()
}

// ofHub writes a function that says something of each page.
func (f *file) ofHub(all []view.Listing, comment, name string, says func(view.Listing) string) {
	f.put("")
	if comment != "" {
		f.put("    /// %s", comment)
	}
	f.put("    pub fn %s(self) -> &'static str {", name)
	f.put("        match self {")
	for _, page := range all {
		f.put("            Hub::%s => %q,", camel(page.Slug), says(page))
	}
	f.put("        }")
	f.put("    }")
}
