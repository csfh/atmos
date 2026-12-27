package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var notificationsPage = Page{
	Slug: "notifications", Group: Desktop, Label: "Notifications",
	About: "Notification banners, Do Not Disturb, and reminders.",
	Sections: []Section{
		{"Notification banners", []Item{
			set("notifications.do_not_disturb", "Do Not Disturb", "Hides notification banners until you turn this off."),
			run("notifications.show_recent", "Show recent notifications", "Brings back up to 6 from the last 24 hours, including those hidden by Do Not Disturb.", "Show"),
			run("notifications.test", "Send a test banner", "Shows where notifications appear on the screen.", "Send"),
			run("notifications.clear", "Clear all banners", "Dismisses every notification on the screen.", "Clear"),
		}},
		{"Reminders", []Item{
			run("notifications.add_reminder", "Add a reminder", "Shows a banner, unless Do Not Disturb is on. Logging out or restarting cancels it.", "Add").fields(field("time", "Time").example("30 min or 14:30"), field("message", "Message").optional().example("Check the oven")),
			list(rows.Reminders, "No reminders", "notifications.reminders"),
		}},
	},
}
