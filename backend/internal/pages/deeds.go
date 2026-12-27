package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

// deed is what an action did that is remembered, in words, and the page that it is done on.
type deed struct{ page, what string }

var deeds = map[string]deed{
	"accounts.set_picture":          {"accounts", "Picture"},
	"agents.connect":                {"agentic", "Connected"},
	"appearance.add_wallpaper":      {"appearance", "Wallpaper added"},
	"appearance.remove_icon_set":    {"appearance", "Icon set removed"},
	"appearance.remove_theme":       {"appearance", "Theme removed"},
	"appearance.remove_wallpaper":   {"appearance", "Wallpaper removed"},
	"apps.add_terminal":             {"applications", "Terminal app added"},
	"apps.add_web":                  {"applications", "Web app added"},
	"apps.set_startup":              {"applications", "Starts at login"},
	"audio.mute_program":            {"sound", "App muted"},
	"audio.set_program_volume":      {"sound", "App volume"},
	"bar.remove_plugin":             {"bar", "Plugin removed"},
	"bar.set_widget":                {"bar", "On the bar"},
	"bluetooth.connect":             {"bluetooth", "Connected"},
	"bluetooth.disconnect":          {"bluetooth", "Disconnected"},
	"bluetooth.forget":              {"bluetooth", "Forgotten"},
	"bluetooth.pair":                {"bluetooth", "Paired"},
	"diagnostics.ignore":            {"diagnostics", "Problem ignored"},
	"diagnostics.notify_crashes":    {"diagnostics", "Crash notifications"},
	"disks.restore":                 {"disks", "Restored from the trash"},
	"displays.arrange":              {"displays", "Arrangement"},
	"displays.set_brightness":       {"displays", "Brightness"},
	"displays.set_mode":             {"displays", "Resolution"},
	"displays.set_rotation":         {"displays", "Rotation"},
	"displays.set_scale":            {"displays", "Scale"},
	"dock.move":                     {"bar", "Moved in the dock"},
	"dock.pin":                      {"bar", "Added to the dock"},
	"dock.unpin":                    {"bar", "Removed from the dock"},
	"environment.remove":            {"environment", "Variable removed"},
	"environment.set":               {"environment", "Variable set"},
	"hooks.add":                     {"hooks", "Script added"},
	"hooks.remove":                  {"hooks", "Script removed"},
	"hooks.set":                     {"hooks", "Script enabled"},
	"idle.draw_screensaver":         {"idle", "Screensaver text"},
	"idle.restore_screensaver":      {"idle", "Screensaver text"},
	"input.add_compose":             {"input", "Compose sequence added"},
	"input.change_compose":          {"input", "Compose sequence changed"},
	"input.remove_compose":          {"input", "Compose sequence removed"},
	"keys.add_shortcut":             {"keybindings", "Shortcut added"},
	"keys.change_shortcut":          {"keybindings", "Shortcut changed"},
	"keys.remove_shortcut":          {"keybindings", "Shortcut removed"},
	"network.vpn":                   {"network", "VPN connected"},
	"network.wifi_forget":           {"network", "Forgotten"},
	"network.wifi_join":             {"network", "Connected"},
	"notifications.cancel_reminder": {"notifications", "Reminder canceled"},
	"omafile.use":                   {"omafile", "Settings loaded"},
	"profiles.remove":               {"profiles", "Removed"},
	"profiles.save":                 {"profiles", "Saved"},
	"profiles.update":               {"profiles", "Updated"},
	"profiles.use":                  {"profiles", "Used"},
	"services.disable":              {"services", "No longer starts automatically"},
	"services.enable":               {"services", "Starts automatically"},
	"services.start":                {"services", "Started"},
	"services.stop":                 {"services", "Stopped"},
	"workspaces.assign":             {"workspaces", "Display assigned"},
	"workspaces.release":            {"workspaces", "Display unassigned"},
	"workspaces.set_layout":         {"windows", "Tiling layout"},
}

// deedOf is that of the action with this name.
func deedOf(action string) (deed, bool) {
	if table, sets := rows.Controls[action]; sets {
		place, _, _ := home(table)
		return deed{place.Page, "Device setting"}, true
	}
	d, ok := deeds[action]
	return d, ok
}
