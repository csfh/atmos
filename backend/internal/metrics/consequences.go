package metrics

import (
	"slices"
	"strings"
)

// What else happens as a service or a program is ended or started, where that is more than anybody would think. The
// lists have it, so that whoever is about to do it can be asked.
const (
	closesAll = "The desktop closes, and every program on it. Unsaved work is lost."
	// What programs talk to each other through.
	needed    = "Most programs need this service, and may not work again until you restart the machine."
	losesWork = " and unsaved work is lost."
)

func begins(name string, all ...string) bool {
	return slices.ContainsFunc(all, func(start string) bool { return strings.HasPrefix(name, start) })
}

// loginScreens show it.
var loginScreens = []string{"greetd.", "sddm.", "gdm.", "lightdm.", "ly."}

// stopping is what else ends with a service, also when it is started again at once.
func stopping(user bool, name string) string {
	switch {
	case user && begins(name, "wayland-wm@", "wayland-session-bindpid@"), // the desktop, and what ends it with the login
		!user && begins(name, "user@", "user-runtime-dir@"), !user && begins(name, loginScreens...):
		return closesAll
	case begins(name, "dbus-broker.", "dbus."):
		return needed
	case !user && begins(name, "docker."): // it can be told to leave them running, which hardly anybody does
		return "All running containers stop. Only those set to restart start again along with Docker."
	}
	return ""
}

// starting is what a service does as it is started. systemd has services of its own for the end of the machine, and
// they stand among all others.
func starting(user bool, name string) string {
	switch {
	case user:
	case begins(name, "systemd-poweroff.", "systemd-halt.", "systemd-reboot.", "systemd-kexec.", "systemd-soft-reboot."):
		return "This shuts down or restarts the machine. Every program closes," + losesWork
	case begins(name, "rescue.", "emergency.", "initrd-", "plymouth-", "omarchy-splash-", "getty@", "console-getty."),
		begins(name, loginScreens...):
		return "This service is meant for when the machine starts or shuts down. It may take over the screen, so save your work first."
	}
	return ""
}

// disabling is what is missing the next time, once a service doesn't start with the machine any more.
func disabling(user bool, name string) string {
	if !user && begins(name, loginScreens...) {
		return "The next time the machine starts, you get a text login instead of the desktop. You can turn this on again until then."
	}
	return ""
}

// desktopPart is a program of the desktop: what it is for, as its name says that to few, and what ends with it.
type desktopPart struct{ role, ending string }

var desktopParts = func() map[string]desktopPart {
	const (
		sound = "Sound, screen recording, and screen sharing stop. If sound doesn't come back, restart audio on the Sound page."
		game  = "The game that runs in it closes, and progress that isn't saved is lost."
	)
	return map[string]desktopPart{
		"Hyprland":       {"Window manager", closesAll},
		"start-hyprland": {"Starts Hyprland", closesAll},
		"systemd":        {"System services", closesAll},
		"quickshell": {"Bar and notifications",
			"The bar, dock, notifications, and wallpaper close. If the bar doesn't come back, restart it on the Bar page."},
		"Xwayland":             {"Games and old apps", "Many games and older apps run in it. All of them close," + losesWork},
		"wineserver":           {"Runs Windows apps", "The Windows programs that it runs close," + losesWork},
		"gamescope":            {"Shows a game", game},
		"gamescope-wl":         {"Shows a game", game},
		"pipewire":             {"Sound and recording", sound},
		"pipewire-pulse":       {"Sound of programs", sound},
		"wireplumber":          {"Sound devices", sound},
		"dbus-broker":          {"Connects programs", needed},
		"dbus-broker-launch":   {"Connects programs", needed},
		"dbus-daemon":          {"Connects programs", needed},
		"systemd-journald":     {"System log", ""},
		"dockerd":              {"Containers", ""},
		"containerd":           {"Containers", ""},
		"gnome-keyring-daemon": {"Saved passwords", ""},
	}
}()

// partOf is what a program is for the desktop. There is a systemd for the machine, and one for each who is logged in.
func partOf(program string, own bool) desktopPart {
	is := desktopParts[program]
	if program == "systemd" && own {
		is.role = "Your services"
	}
	return is
}
