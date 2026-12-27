package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestInstalledServicesAreAskedForWhenTheyChange(t *testing.T) {
	dir := t.TempDir()
	wants := filepath.Join(dir, "multi-user.target.wants")
	unit := filepath.Join(dir, "a.service")
	do := func(err error) {
		t.Helper()
		if err != nil {
			t.Fatal(err)
		}
	}
	link := filepath.Join(t.TempDir(), "user") // as with dotfiles
	do(os.Symlink(dir, link))
	do(os.Mkdir(wants, 0o755))
	do(os.WriteFile(unit, []byte("[Install]"), 0o644))
	var u unitFiles
	now, times, failing := time.Now(), 0, false
	look := func(what string, asks bool) {
		t.Helper()
		before := times
		files, err := u.files(now, func() ([]string, error) {
			return []string{link, filepath.Join(dir, "none")}, nil
		}, func() ([]unitFile, error) {
			times++
			if failing {
				return nil, errors.New("no answer")
			}
			return []unitFile{{"a.service", "enabled"}}, nil
		})
		if (times > before) != asks {
			t.Errorf("%s: asked is %v", what, times > before)
		}
		if failing != (err != nil) || !failing && len(files) != 1 {
			t.Errorf("%s: %v, %v", what, files, err)
		}
	}
	look("at first", true)
	look("nothing changed", false)
	do(os.Symlink(unit, filepath.Join(wants, "a.service")))
	look("enabled", true)
	look("after that", false)
	do(os.Remove(filepath.Join(wants, "a.service")))
	look("disabled", true)
	do(os.WriteFile(unit, []byte("[Install]\nAlias=b.service"), 0o644))
	look("edited", true)
	look("after the edit", false)
	now = now.Add(6 * time.Minute)
	look("much later", true)
	failing = true
	now = now.Add(6 * time.Minute)
	look("no answer", true)
	failing = false
	look("again", true)
}

func TestAServiceSaysWhyItFailed(t *testing.T) {
	for _, c := range []struct{ verb, said, want string }{
		{"restart", "Job for a.service failed because the control process exited with error code.", "a did not start: its program ended with an error"},
		{"start", "Job for a.service failed because a fatal signal was delivered to the control process.", "a did not start: its program crashed"},
		{"start", "Job for a.service failed because start of the service was attempted too often.", "a did not start: it has failed too often in a short time"},
		{"start", "Job for a.service failed because a timeout was exceeded.", "a did not start: it took too long"},
		{"stop", "Job for a.service timed out.", "a did not stop: it took too long"},
		{"stop", "Job for a.service canceled.", "a did not stop: systemd gives no reason"},
		{"start", "Job for a.service failed because of unavailable resources or another system error.", "a did not start: something that it needs is missing"},
		{"enable", "Access denied", "Access denied"},
		{"enable", "Failed to enable unit: File '/etc/systemd/system/display-manager.service' already exists and is a symlink to /usr/lib/systemd/system/greetd.service", "only one login screen can start at boot, which is greetd now"},
	} {
		if got := unserved(c.verb, "a.service", errors.New(c.said)); got.Error() != c.want {
			t.Errorf("%q is told as %q, not %q", c.said, got, c.want)
		}
	}
}

func TestWithoutThePasswordItIsNotAllowed(t *testing.T) {
	for said, want := range map[string]string{
		"Failed to restart cups.service: Access denied":                 "permission was not given",
		"Could not set time zone: Interactive authentication required.": "permission was not given",
		"Failed to restart cups.service: Unit cups.service not found.":  "Failed to restart cups.service: Unit cups.service not found.",
	} {
		if got := allowed(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q", said, got)
		}
	}
	if allowed(nil) != nil {
		t.Error("it was allowed")
	}
}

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
