package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var agenticPage = Page{
	Slug: "agentic", Group: Apps, Label: "Agentic",
	About: "Choose which coding agents can read and change your settings.",
	Sections: []Section{
		{"Coding agents", []Item{
			note("Connected agents can read and change all that you can on these pages, also environment variables, reminders, accounts, and security. What needs your password still asks you, and the Changes page lists what they changed and can undo it. They connect through an MCP server, which `atmos mcp` starts."),
			list(rows.Agents, "No coding agents are installed", "agents.installed").switches("Coding agent", "Connected"),
		}},
		{"Related", []Item{
			link("defaults"),
			link("changes"),
		}},
	},
}
