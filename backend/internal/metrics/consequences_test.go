package metrics

import (
	"strings"
	"testing"
)

// Nobody loses the desktop to a press beside a name that says little, or turns the machine off by starting a service.
func TestAServiceSaysWhatElseHappens(t *testing.T) {
	for what, of := range map[string]struct {
		says   func(user bool, name string) string
		user   bool
		begins string
		names  []string
	}{
		"the desktop":        {stopping, true, "The desktop closes", []string{"wayland-wm@hyprland.desktop", "wayland-session-bindpid@14593"}},
		"the login":          {stopping, false, "The desktop closes", []string{"user@1000", "user-runtime-dir@1000", "greetd"}},
		"programs":           {stopping, true, "Most programs", []string{"dbus-broker"}},
		"those of all":       {stopping, false, "Most programs", []string{"dbus-broker"}},
		"containers":         {stopping, false, "All running containers", []string{"docker"}},
		"itself":             {stopping, false, "", []string{"docker-registry", "cups", "lynx"}},
		"itself, of mine":    {stopping, true, "", []string{"pipewire", "wayland-wm-app-daemon"}},
		"the machine":        {starting, false, "This shuts down or restarts", []string{"systemd-poweroff", "systemd-reboot", "systemd-soft-reboot", "systemd-halt"}},
		"the screen":         {starting, false, "This service is meant for", []string{"rescue", "emergency", "plymouth-poweroff", "getty@tty1", "sddm"}},
		"nothing else":       {starting, false, "", []string{"cups", "systemd-homed", "docker"}},
		"the desktop, later": {disabling, false, "The next time the machine starts", []string{"greetd", "sddm"}},
		"nothing, later":     {disabling, false, "", []string{"cups", "sddm-helper"}},
		"mine":               {starting, true, "", []string{"rescue"}},
	} {
		for _, name := range of.names {
			if said := of.says(of.user, name+".service"); !strings.HasPrefix(said, of.begins) || (said == "") != (of.begins == "") {
				t.Errorf("%s: %s says %q", what, name, said)
			}
		}
	}
}

func TestAPartOfTheDesktopSaysWhatItIsFor(t *testing.T) {
	if mine, all := partOf("systemd", true), partOf("systemd", false); mine.role != "Your services" || all.role != "System services" || mine.ending != closesAll {
		t.Errorf("%v %v", mine, all)
	}
	for name, part := range desktopParts {
		if part.role == "" || len(part.role) > len("Bar and notifications") { // the narrowest window has room for as much
			t.Errorf("%s is told as %q", name, part.role)
		}
	}
	if other := partOf("firefox", true); other != (desktopPart{}) {
		t.Errorf("%v", other)
	}
}

func TestAShellTakesItForOneWord(t *testing.T) {
	for text, want := range map[string]string{"org.x.Paint.desktop": "org.x.Paint.desktop", "my app": "'my app'", "it's": `'it'\''s'`, "$(x)": "'$(x)'"} {
		if got := shellWord(text); got != want {
			t.Errorf("%q becomes %q", text, got)
		}
	}
}
