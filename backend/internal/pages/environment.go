package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var environmentPage = Page{
	Slug: "environment", Group: Apps, Label: "Environment",
	About: "Environment variables for the programs you start.",
	Sections: []Section{
		{"Environment variables", []Item{
			run("environment.set", "Add a variable", "Applies to programs you open from now on. Variables you set are listed first.", "Add").fields(field("name", "Name").example("EDITOR"), field("value", "Value").long().named().example("nvim")),
			list(rows.Variables, "No variables", "environment.variables").find("variables").kept(),
		}},
	},
}
