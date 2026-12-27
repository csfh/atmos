package metrics

import "testing"

func TestServicesHaveTheNamesPeopleUse(t *testing.T) {
	for name, want := range map[string]string{
		"sshd.service":                                 "sshd",
		`app-print\x2dapplet@autostart.service`:        "print-applet",
		"app-com.mitchellh.ghostty.service":            "com.mitchellh.ghostty",
		"app-store.service":                            "app-store",
		"dbus-:1.39-org.a11y.atspi.Registry@0.service": "org.a11y.atspi.Registry",
		"wayland-wm@hyprland.desktop.service":          "wayland-wm@hyprland.desktop",
		`odd\xzz.service`:                              `odd\xzz`,
		`odd\x2`:                                       `odd\x2`,
		`odd\xé`:                                       `odd\xé`,
	} {
		if got := serviceTitle(name); got != want {
			t.Errorf("%s: %q, not %q", name, got, want)
		}
	}
}

func TestServicesSayMoreThanTheirName(t *testing.T) {
	for _, c := range []struct{ name, about, want string }{
		{"limine-sync.service", "[limine-sync.service] copies boot entries", "copies boot entries"},
		{"limine-sync.service", "[limine-sync]: copies boot entries", "copies boot entries"},
		{"limine-sync.service", "[other.service] copies boot entries", "[other.service] copies boot entries"},
		{"gamemoded.service", "gamemoded", ""},
		{"one.service", "[one.service]", ""},
		{"cups.service", "CUPS Scheduler", "CUPS Scheduler"},
		{"odd.service", "[odd", "[odd"},
	} {
		if got := serviceAbout(c.name, c.about); got != c.want {
			t.Errorf("%s, %q: %q", c.name, c.about, got)
		}
	}
}
