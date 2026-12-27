package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var servicesPage = Page{
	Slug: "services", Group: Admin, Label: "Services",
	About: "Programs that run in the background.",
	Sections: []Section{
		{"Your services", []Item{
			// Most have none, and nothing else would say why.
			note("Most services without a switch start when something needs them."),
			list(rows.UserServices, "No services", "services.user").find("your services").holds("services").orders("Status", "Service", "Starts at login").valuesAndSwitches("Service", "Status", "Starts at login").kept(),
		}},
		{"System services", []Item{
			note("Changes ask for your password. Most services without a switch start when something needs them."),
			list(rows.SystemServices, "No services", "services.system").find("system services").orders("Status", "Service", "Starts at boot").valuesAndSwitches("Service", "Status", "Starts at boot").kept(),
		}},
	},
}
