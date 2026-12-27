package metrics

import (
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// defaultFiles are what Omarchy's commands look into for the default apps, and write, and the icons of these.
var defaultFiles = Files(5*time.Second, ".config/mimeapps.list", ".config/hyprland-mimeapps.list",
	".local/share/applications/mimeapps.list", ".config/xdg-terminals.list",
	omarchyState+"defaults/editor", ".config/omarchy/defaults/agent", drawnIcons)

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
			Find:   func(h *Host) ([]Option, error) { return installed(h, d.command, d.offers) },
			Called: func(app string) string { return appLabel(app, d.offers) },
			Read:   func(h *Host) (string, error) { return defaultApp(h, d.command, d.offers) },
			Write: func(h *Host, app string) error {
				if d.command == "omarchy-default-agent" { // without --select it opens too
					args := []string{"--select", app}
					if app == localModel { // without its model Omarchy forgets which it was
						model, err := h.Text(h.Home(".config/omarchy/defaults/local-model"))
						if err != nil {
							return err
						}
						if model = strings.TrimSpace(model); model != "" {
							args = append(args, model)
						}
					}
					return slowly(h, d.command, args...)
				}
				return slowly(h, d.command, app)
			},
		})
	}
}

type known struct{ value, label, command string }

const localModel = "local"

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
	// All that Omarchy can open, by name.
	agents = []known{
		{"amp", "Amp", "amp"}, {"agy", "Antigravity", "agy"}, {"claude", "Claude Code", "claude"}, {"codex", "Codex", "codex"},
		{"crush", "Crush", "crush"}, {"cursor-agent", "Cursor CLI", "cursor-agent"}, {"dsh", "DeepSeek Harness", "dsh"}, {"devin", "Devin CLI", "devin"},
		{"freebuff", "Freebuff", "freebuff"}, {"copilot", "GitHub Copilot", "copilot"}, {"grok", "Grok", "grok"}, {"hermes", "Hermes", "hermes"},
		{"kilo", "Kilo", "kilo"}, {"kimi", "Kimi", "kimi"}, {"mcode", "MiniMax Code", "mcode"}, {"muse", "Muse Code", "muse"},
		{"omp", "Oh My Pi", "omp"}, {"openclaw", "OpenClaw", "openclaw"}, {"opencode", "OpenCode", "opencode"}, {"ori", "Ori", "ori"},
		{"pi", "Pi", "pi"}, {"qwen", "Qwen Code", "qwen"},
		// Opens in Pi. No program is called that, so it is only offered where it is set already.
		{localModel, "Local model", localModel},
	}
)

// agent is the one with this name, for those that are named in the source: it has to be there.
func agent(name string) known {
	at := slices.IndexFunc(agents, func(a known) bool { return a.value == name })
	return agents[at]
}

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
		options = append(options, opt(now, appLabel(now, offers)))
	}
	return options, nil
}

// appLabel is what a default app is called, also one that isn't known here.
func appLabel(app string, offers []known) string {
	if i := slices.IndexFunc(offers, func(k known) bool { return k.value == app }); i >= 0 {
		return offers[i].label
	}
	return titled(strings.TrimSuffix(app, ".desktop"))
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
