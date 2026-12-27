package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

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
