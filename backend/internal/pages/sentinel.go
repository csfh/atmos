package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var sentinelPage = Page{
	Slug: "sentinel", Group: Overview, Label: "Sentinel",
	About: "Heavy programs, open ports, and anything that needs attention.",
	Sections: []Section{
		{"Needs attention", []Item{
			list(problems, "Nothing is wrong", "diagnostics.problems").well(),
		}},
		{"Busiest programs", []Item{
			note(fullThread),
			list(rows.Processes, "Nothing is running", "system.processes").find("programs").orders("Processor", "Memory").amounts("Program", "Processor", "Memory").restless(),
		}},
		{"Open ports", []Item{
			list(rows.Ports, "No open ports", "network.listening", "security.firewall"),
			note("These programs accept connections. Other machines can reach the ones that are open to the network, unless the firewall blocks them."),
		}},
		{"Related", []Item{
			link("monitor"),
			link("security"),
			link("diagnostics"),
		}},
	},
}
