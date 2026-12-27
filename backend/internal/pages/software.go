package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var softwarePage = Page{
	Slug: "software", Group: Apps, Label: "Software",
	About: "Installed packages and updates.",
	Sections: []Section{
		{"Updates", []Item{
			run("software.check_updates", "Check for updates", "The list is also refreshed every hour.", "Check"),
			run("system.update", "Update now", "Updates Omarchy and every package. Opens in a terminal window.", "Update"),
			list(rows.Updates, "Everything is up to date", "software.updates").well().find("updates").values("Package", "Version").kept(),
		}},
		{"Installed packages", []Item{
			run("software.add", "Install a package", "Choose one in Omarchy's package search. Opens in a terminal window.", "Browse"),
			list(rows.Packages, "No packages", "software.packages").find("packages").orders("Package", "Size").long().amounts("Package", "Version", "Size"),
		}},
	},
}
