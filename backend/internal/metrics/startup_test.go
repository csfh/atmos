package metrics

import (
	"maps"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A web app that is gone isn't opened by the next login either.
// So is one that starts with the login: it is found wherever it is listed.
func TestAFlatpakAppOfTheUserStartsAtLogin(t *testing.T) {
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	folder := filepath.Join(root, h.Home(ownFlatpaks+"/applications"))
	if err := os.MkdirAll(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(folder+"/org.x.Game.desktop", []byte("[Desktop Entry]\nType=Application\nName=Game\nExec=game\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := h.Act("apps.set_startup", args{"id": "org.x.Game", "on": true}); err != nil {
		t.Fatal(err)
	}
	if text, err := h.Fresh().Text(h.Home(ownAutostart + "/org.x.Game.desktop")); err != nil || !strings.Contains(text, "Name=Game") {
		t.Errorf("%q, %v", text, err)
	}
}

func TestAnUninstalledWebAppDoesNotStartAtLogin(t *testing.T) {
	root := machine(t, "before")
	do := func(run func(*metric.Host, metric.Args) (string, error), args metric.Args) {
		t.Helper()
		if _, err := run(metric.NewHost(root, time.Now()), args); err != nil {
			t.Fatal(err)
		}
	}
	file := filepath.Join(root, "home/user/.config/autostart/Mail.desktop")
	there := func() bool { _, err := os.Stat(file); return err == nil }
	do(setStartup, metric.Args{"id": "Mail", "on": true})
	if !there() {
		t.Fatal("it doesn't start at login")
	}
	do(uninstall, metric.Args{"id": "Mail"})
	if there() {
		t.Error("the login still opens it")
	}
	// What somebody wrote themselves stays.
	if err := os.WriteFile(file, []byte("[Desktop Entry]\nType=Application\nName=Mail\nExec=mine\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	do(uninstall, metric.Args{"id": "Mail"})
	if !there() {
		t.Error("a file of the user's own is gone")
	}
}

// Both lists of apps say the same of one that the system itself starts at login, also once somebody has turned
// that off.
func TestAppsThatTheSystemStarts(t *testing.T) {
	root := t.TempDir()
	put := func(file, text string) {
		t.Helper()
		if err := os.MkdirAll(filepath.Dir(root+file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(root+file, []byte("[Desktop Entry]\nType=Application\n"+text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for _, id := range []string{"on", "off", "gnome", "never"} {
		put("/usr/share/applications/"+id+".desktop", "Name="+id+"\n")
	}
	for _, id := range []string{"on", "off", "gnome"} {
		more := map[string]string{"gnome": "OnlyShowIn=GNOME;\n"}[id]
		put("/etc/xdg/autostart/"+id+".desktop", "Name="+id+"\nExec=sh\n"+more)
	}
	h := metric.NewHost(root, time.Now())
	put(strings.TrimPrefix(h.Home(".config/autostart/off.desktop"), root), "Hidden=true\n")
	rows, err := installedApps(h)
	if err != nil {
		t.Fatal(err)
	}
	got := map[string]bool{}
	for _, row := range rows {
		got[row["id"].(string)] = row["at_login"].(bool)
	}
	if want := map[string]bool{"on": true, "off": false, "gnome": false, "never": false}; !maps.Equal(got, want) {
		t.Errorf("they start at login: %v, not %v", got, want)
	}
}
