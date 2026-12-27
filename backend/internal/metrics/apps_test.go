package metrics

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy removes the launchers of terminal apps. Others that only have to do with a terminal are left alone.
func TestALauncherOfATerminalAppIsKnown(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	mine := h.Home(".local/share/applications")
	for exec, want := range map[string]string{
		"xdg-terminal-exec --app-id=TUI.tile -e btop":   appOfTerminal,
		"xdg-terminal-exec -e btop --all":               appOfTerminal,
		"$TERMINAL --class=TUI.float -e dua i":          appOfTerminal,
		"xdg-terminal-exec":                             appOfLauncher,
		"xdg-terminal-exec my-editor":                   appOfLauncher,
		"xdg-terminal-exec --title=a-e my-editor":       appOfLauncher,
		"omarchy-launch-terminal":                       appOfLauncher,
		"omarchy-launch-webapp https://example.com -e ": appOfWeb,
	} {
		if got := (entry{"Exec": exec}).uninstalls(h, mine, "x"); got != want {
			t.Errorf("%s: %q, not %q", exec, got, want)
		}
	}
	if got := (entry{"Exec": "xdg-terminal-exec -e btop"}).uninstalls(h, "/var/lib/flatpak/exports/share/applications", "x"); got != "" {
		t.Errorf("one that isn't the user's: %q", got)
	}
}

// Flatpak has apps for one user, too, and is told which of them to uninstall and where from.
func TestAFlatpakAppIsUninstalledFromWhereItIs(t *testing.T) {
	root := machine(t, "before")
	write := func(file, text string) {
		t.Helper()
		file = filepath.Join(root, file)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	const own, mine = "home/user/.local/share/flatpak/exports/share/applications/", "home/user/.local/share/applications/"
	launcher := func(of string) string {
		return "[Desktop Entry]\nType=Application\nName=Game\nExec=flatpak run x\nX-Flatpak=" + of + "\n"
	}
	write(own+"org.x.Game.desktop", launcher("org.x.Game"))
	write(own+"org.x.Game.editor.desktop", launcher("org.x.Game"))
	write(own+"org.x.Trick.desktop", launcher("org.x.Trick; reboot"))
	// The user has their own launcher of this one, and nothing of Flatpak's is in it.
	write(own+"org.x.Stream.desktop", launcher("org.x.Stream"))
	write(mine+"org.x.Stream.desktop", "[Desktop Entry]\nType=Application\nName=Stream\nExec=\"/home/user/my stream\"\n")

	h := metric.NewHost(root, time.Now())
	for id, want := range map[string]string{
		"org.x.Game": "--user org.x.Game", "org.x.Game.editor": "--user org.x.Game", "org.x.Stream": "--user org.x.Stream",
		"org.x.Paint": "--system org.x.Paint", "org.x.Trick": "",
	} {
		_, err := uninstall(h, metric.Args{"id": id})
		all := h.Did()
		did := all[len(all)-1]
		if want == "" {
			if err == nil || slices.ContainsFunc(all, func(line string) bool { return strings.Contains(line, "Trick") }) {
				t.Errorf("%s: %v %s", id, err, did)
			}
		} else if err != nil || !strings.HasSuffix(did, "flatpak uninstall "+want) {
			t.Errorf("%s: %v %s", id, err, did)
		}
	}
}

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

func TestProgramLooks(t *testing.T) {
	root := t.TempDir()
	write := func(file, text string) {
		t.Helper()
		if err := errors.Join(os.MkdirAll(filepath.Dir(root+file), 0o755), os.WriteFile(root+file, []byte(text), 0o644)); err != nil {
			t.Fatal(err)
		}
	}
	apps, pictures := "/usr/share/applications/", "/usr/share/icons/hicolor/64x64/apps/"
	mail, browser := pictures+"mail.png", pictures+"browser.png"
	write(mail, "")
	write(browser, "")
	check := func(want look, names ...string) {
		t.Helper()
		if got := programLooks(metric.NewHost(root, time.Now()))(names...); got != want {
			t.Errorf("%q is %+v, not %+v", names, got, want)
		}
	}
	write(apps+"a-mail.desktop", "[Desktop Entry]\nName=Mail\nIcon=mail\nExec=chromium --app=https://mail.example --new-window\n")
	check(look{"", mail}, "chromium") // Not called after what it was opened for.
	write(apps+"browser.desktop", "[Desktop Entry]\nName=Chromium Browser\nIcon=browser\nExec=/usr/bin/chromium %U\n")
	check(look{"Chromium Browser", browser}, "chromium")
	check(look{"Chromium Browser", browser}, "Web Content", "chromium")
	// By what else it is called, and never what only runs others.
	write(apps+"com.example.Chrome.desktop", "[Desktop Entry]\nName=Chrome\nIcon=mail\nExec=/usr/bin/chrome-stable\n")
	write(apps+"script.desktop", "[Desktop Entry]\nName=Script\nIcon=mail\nExec=bash -c thing\nStartupWMClass=Thing\n")
	write(apps+"nothing.desktop", "[Desktop Entry]\nName=Nothing\nExec=nvim %F\n")
	check(look{"Chrome", mail}, "", "chrome")
	check(look{"Script", mail}, "thing")
	write(apps+"portal.desktop", "[Desktop Entry]\nName=Portal\nIcon=mail\nExec=/usr/lib/portal-gtk\nNoDisplay=true\n")
	check(look{"", mail}, "portal-gtk")
	for _, name := range []string{"bash", "nvim", "claude"} {
		check(look{}, name)
	}
	// A coding agent is opened by Omarchy, which isn't the agent.
	write(apps+"omarchy-agent-claude.desktop", "[Desktop Entry]\nName=Claude Code\nIcon=mail\nExec=omarchy-agent --agent claude\n")
	check(look{"Claude Code", mail}, "claude")
	check(look{"Claude Code", mail}, "", "claude")
	check(look{}, "omarchy")
	// One that the menu has twice hides one of them.
	write(apps+"com.example.Surf.desktop", "[Desktop Entry]\nName=Surf\nIcon=mail\nExec=/usr/bin/surf-stable %U\nNoDisplay=true\n")
	check(look{"", mail}, "surf")
	write(apps+"surf-stable.desktop", "[Desktop Entry]\nName=Example Surf\nIcon=mail\nExec=/usr/bin/surf-stable %U\n")
	check(look{"Example Surf", mail}, "surf")
	check(look{"Example Surf", mail}, "surf-stable")
	// A web app that is hidden is not the browser.
	write(apps+"notes.desktop", "[Desktop Entry]\nName=Notes\nIcon=mail\nExec=surf-stable --app=x\nNoDisplay=true\n")
	check(look{"", mail}, "notes")
}

func TestAShellTakesItForOneWord(t *testing.T) {
	for text, want := range map[string]string{"org.x.Paint.desktop": "org.x.Paint.desktop", "my app": "'my app'", "it's": `'it'\''s'`, "$(x)": "'$(x)'"} {
		if got := shellWord(text); got != want {
			t.Errorf("%q becomes %q", text, got)
		}
	}
}

// An entry is read in more forms than most are written in, and in each of them it can be switched.
func TestAnEntryIsSwitchedAsItIsRead(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	hidden := func(text string) bool {
		t.Helper()
		if err := h.Edit("/a.desktop", func(string) (string, error) { return text, nil }); err != nil {
			t.Fatal(err)
		}
		e, err := readEntry(h.Fresh(), "/a.desktop")
		if err != nil || e["Exec"] != "paint" {
			t.Errorf("%q: %v, %v", text, e, err)
		}
		return e.yes("Hidden")
	}
	for _, text := range []string{
		"[Desktop Entry]\nExec=paint\n",
		"# mine\n [Desktop Entry] \nExec = paint\n Hidden = false\n",
		"[Desktop Entry]\r\nHidden=true\r\nExec=paint\r\n[Desktop Action new]\r\nExec=paint -n\r\n",
	} {
		if off := idleEntry(text, false); !hidden(off) {
			t.Errorf("%q is still on: %q", text, off)
		}
		if on, err := startingEntry(h, "a", text, false); err != nil || hidden(on) {
			t.Errorf("%q is still off: %q, %v", text, on, err)
		}
	}
}
