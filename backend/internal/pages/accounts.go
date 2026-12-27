package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var accountsPage = Page{
	Slug: "accounts", Group: Admin, Label: "Accounts",
	About: "Your name, picture, password, and groups.",
	Sections: []Section{
		{"Your account", []Item{
			set("accounts.full_name", "Full name", "Asks for your password."),
			set("accounts.user", "Username", ""),
			with("accounts.picture", "Picture", "Shown on the login screen.",
				always(run("accounts.set_picture", "Change the picture", "", "Choose").opens("png", "jpg", "jpeg", "webp"))),
			run("accounts.password", "Password", "An encrypted system drive gets the same password. Opens in a terminal window, so Atmos never sees it.", "Change"),
		}},
		{"Git", []Item{
			set("accounts.git_name", "Git name", "Shown on your commits."),
			set("accounts.git_email", "Git email", "Shown on your commits."),
			note("The Compose sequences Space n and Space e type what you set here."),
		}},
		{"Your groups", []Item{
			list(rows.Groups, "No groups", "accounts.groups", "accounts.user"),
		}},
		{"Related", []Item{
			link("security"),
		}},
	},
}
