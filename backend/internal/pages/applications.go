package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var applicationsPage = Page{
	Slug: "applications", Group: Apps, Label: "Applications",
	About: "Installed apps, and apps that start at login.",
	Sections: []Section{
		{"Startup apps", []Item{
			list(rows.Startup, "No apps start at login", "apps.startup").switches("App", "Starts at login"),
		}},
		{"Installed apps", []Item{
			run("apps.add_web", "Add a web app", "Opens a website in its own window, with the website's icon.", "Add").fields(field("name", "Name").example("Wikipedia"), field("address", "Website address").example("wikipedia.org")),
			run("apps.add_terminal", "Add a terminal app", "Runs a command in a terminal window when you open it.", "Add").fields(field("name", "Name").example("System monitor"), field("command", "Command").long().example("btop")),
			list(rows.Apps, "No apps", "apps.installed").find("apps").orders("App", "Starts at login").switches("App", "Starts at login").kept(),
		}},
	},
}
