package metrics

import (
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// defaultFiles are what Omarchy's commands look into for the default apps, and write.
var defaultFiles = Files(5*time.Second, ".config/mimeapps.list", ".config/hyprland-mimeapps.list",
	".local/share/applications/mimeapps.list", ".config/xdg-terminals.list",
	omarchyState+"defaults/editor", ".config/omarchy/defaults/agent")

func init() {
	for name, d := range map[string]struct {
		command string
		offers  []known
	}{
		"defaults.browser":  {"omarchy-default-browser", browsers},
		"defaults.terminal": {"omarchy-default-terminal", terminals},
		"defaults.editor":   {"omarchy-default-editor", editors},
		"defaults.agent":    {"omarchy-default-agent", agents},
	} {
		Register(Choice{
			Name: name, On: defaultFiles, Keep: NoHistory,
			Find: func(h *Host) ([]Option, error) { return installed(h, d.command, d.offers) },
			Read: func(h *Host) (string, error) { return defaultApp(h, d.command, d.offers) },
			Write: func(h *Host, app string) error {
				if d.command == "omarchy-default-agent" { // without this it opens too
					return slowly(h, d.command, "--select", app)
				}
				return slowly(h, d.command, app)
			},
		})
	}
}

type known struct{ value, label, command string }

var (
	browsers = []known{
		{"chromium", "Chromium", "chromium"}, {"chrome", "Chrome", "google-chrome-stable"}, {"brave", "Brave", "brave"},
		{"brave-origin", "Brave Origin", "brave-origin"}, {"edge", "Edge", "microsoft-edge-stable"}, {"firefox", "Firefox", "firefox"},
		{"zen", "Zen", "zen-browser"}, {"ladybird", "Ladybird", "ladybird"},
	}
	terminals = []known{
		{"ghostty", "Ghostty", "ghostty"}, {"alacritty", "Alacritty", "alacritty"}, {"kitty", "Kitty", "kitty"}, {"foot", "Foot", "foot"},
	}
	editors = []known{
		{"nvim", "Neovim", "nvim"}, {"plain", "Plain", "plain"}, {"code", "VS Code", "code"}, {"cursor", "Cursor", "cursor"},
		{"zed", "Zed", "zeditor"}, {"sublime_text", "Sublime Text", "subl"}, {"helix", "Helix", "helix"}, {"vim", "Vim", "vim"},
		{"emacs", "Emacs", "emacs"},
	}
	agents = []known{
		{"claude", "Claude Code", "claude"}, {"codex", "Codex", "codex"}, {"opencode", "OpenCode", "opencode"}, {"pi", "Pi", "pi"},
		{"crush", "Crush", "crush"}, {"grok", "Grok", "grok"},
	}
)

// installed offers what is on this machine, and what is set now even if it isn't known here.
func installed(h *Host, command string, offers []known) ([]Option, error) {
	now, err := defaultApp(h, command, offers)
	if err != nil {
		now = ""
	}
	var options []Option
	looks := programLooks(h)
	for _, k := range offers {
		if h.Has(k.command) || k.value == now {
			options = append(options, Option{Value: k.value, Label: k.label, Icon: looks(k.command).icon})
		}
	}
	if now != "" && !slices.ContainsFunc(options, func(o Option) bool { return o.Value == now }) {
		options = append(options, opt(now, titled(strings.TrimSuffix(now, ".desktop"))))
	}
	return options, nil
}

func defaultApp(h *Host, command string, offers []known) (string, error) {
	now, err := line(h, command)
	if err == nil && now == "" {
		err = Absent("not set")
	}
	for _, k := range offers { // it may answer with the program's name
		if now == k.command {
			return k.value, err
		}
	}
	return now, err
}
