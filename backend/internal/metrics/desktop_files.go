package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	omarchyShare = "/usr/share/omarchy/"
	omarchyState = ".local/state/omarchy/"
	currentTheme = omarchyState + "current/theme/"
	desktop      = "org.gnome.desktop.interface"
)

// The files that say how the desktop looks. Whoever changes them, the window follows at once.
var (
	colorsFile   = Files(polled/4, currentTheme+"colors.toml")
	styleFiles   = Files(polled, shellStyle, currentTheme+"shell.toml")
	configFile   = Files(polled, shellConfig)
	switchFiles  = Files(polled, omarchyState+"toggles/", omarchyState+"indicators/")
	settingsFile = Files(polled, ".config/dconf/user")
	themeFiles   = Files(polled, omarchyState+"current/theme.name", ".config/omarchy/themes/")
	iconFiles    = Files(5*time.Second, omarchyState+"current/icons.name", ".config/omarchy/icons/")
	// drawnIcons is written once the icons of all apps are drawn, in the colors of another theme or by another set.
	drawnIcons = omarchyState + "current/icons.revision"
	fontFile   = Files(5*time.Second, ".config/fontconfig/fonts.conf")
)
