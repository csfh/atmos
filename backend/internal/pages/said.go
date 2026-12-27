package pages

// What is said on more than one page, or only while it is so.
const (
	// fullThread is said as the share of a program is of one thread, and that of the machine of all.
	fullThread = "A program that keeps one processor thread fully busy shows 100%."
	// closes is what to know before a session ends.
	closes = "Your programs will be closed. Unsaved work may be lost."
	// moveApps is only shown where there are several.
	moveApps = "Drag an app by its icon to move it."
	// composeFirst and noCompose are how to type a sequence, with a Compose key and without one.
	composeFirst = "Press the Compose key first, and then the keys shown, one after another."
	noCompose    = "If you have no Compose key yet, choose it for the Caps Lock key above."
	// byKeys is only shown where the list has a search.
	byKeys = "To see what a key combination does, search for its keys, such as Super + W."
	// keepOpen and keepOpenOn are what it is to keep a workspace open: with one display, and with several, where it
	// needs one of them for that.
	keepOpen   = "A workspace that is kept open stays there even when it is empty."
	keepOpenOn = "Choose a display for a workspace to keep it open even when it is empty."
)

// desktopMetrics are what the drawing of the desktop shows.
var desktopMetrics = []string{
	"appearance.theme", "appearance.themes", "appearance.wallpaper", "appearance.wallpapers",
	"windows.gaps_in", "windows.gaps_out", "windows.border", "windows.corners", "windows.rounding",
	"windows.transparency", "windows.layout", "windows.blur", "windows.blur_size",
	"bar.position", "bar.height", "bar.width", "bar.background", "bar.visible",
}
