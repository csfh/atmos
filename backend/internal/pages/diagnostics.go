package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var diagnosticsPage = Page{
	Slug: "diagnostics", Group: Admin, Label: "Diagnostics",
	About: "Problems on this machine, and a report to share.",
	Sections: []Section{
		{"Problems", []Item{
			list(problems, "Nothing is wrong", "diagnostics.problems").well(),
		}},
		{"Hardware check", []Item{
			note("Checks whether the parts of this machine have working drivers. Parts that it doesn't have are left out."),
			list(rows.Checked, "Nothing to check", "diagnostics.hardware").values("Part", "Result"),
		}},
		{"Diagnostic report", []Item{
			run("diagnostics.copy", "Copy a report", "Lists your hardware and any problems, without your name or addresses.", "Copy"),
			run("diagnostics.save", "Save a report", "Saves the same report as a file.", "Save as").saves("atmos-report.md"),
		}},
		{"Crashed programs", []Item{
			note("Crashes in the last 30 days. Diagnose asks your coding agent for the cause. The switch is for crash notifications."),
			list(rows.Crashed, "No programs crashed", "diagnostics.crashes", "tweaks.crash_reports").find("programs").orders("Crashes", "Program", "Notify").valuesAndSwitches("Program", "Crashes", "Notify"),
		}},
		{"Related", []Item{
			link("sentinel"),
			link("system"),
			link("tweaks"),
		}},
	},
}
