package metrics

import (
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
