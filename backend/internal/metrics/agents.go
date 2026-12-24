package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"path"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// link is how an agent is told about Atmos's MCP server, and where it writes that down.
type link struct {
	id, label, program string
	file               string   // in the home directory
	add, remove        []string // its own command. Without one, the file is changed.
}

func init() {
	Register(Table{
		Name: "agents.installed", On: Every(10 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("icon"), FlagColumn("connected"), FlagColumn("can_connect")},
		Read:    agentList,
	})
	Offer(Action{Name: "agents.connect", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Logs: func(h *Host, a Args) string {
		agents, _ := agentList(h)
		return switched(called(agents, "id", a.Text("id")), a)
	}, Run: connectAgent})
}

// serve is the command that agents run to reach Atmos.
var serve = []string{"atmos", "mcp"}

// links are in the order of their names.
var links = []link{
	{"agy", "Antigravity", "agy", ".gemini/config/mcp_config.json",
		[]string{"mcp", "add", "atmos", "atmos", "mcp"}, []string{"mcp", "remove", "atmos"}},
	{"claude", "Claude Code", "claude", ".claude.json",
		[]string{"mcp", "add", "--scope", "user", "atmos", "--", "atmos", "mcp"}, []string{"mcp", "remove", "--scope", "user", "atmos"}},
	{"codex", "Codex", "codex", ".codex/config.toml",
		[]string{"mcp", "add", "atmos", "--", "atmos", "mcp"}, []string{"mcp", "remove", "atmos"}},
	{"crush", "Crush", "crush", "", nil, nil},
	{"cursor-agent", "Cursor CLI", "cursor-agent", ".cursor/mcp.json", nil, nil},
	{"gemini", "Gemini", "gemini", ".gemini/settings.json",
		[]string{"mcp", "add", "--scope", "user", "atmos", "atmos", "mcp"}, []string{"mcp", "remove", "--scope", "user", "atmos"}},
	{"copilot", "GitHub Copilot", "copilot", ".copilot/mcp-config.json",
		[]string{"mcp", "add", "atmos", "--", "atmos", "mcp"}, []string{"mcp", "remove", "atmos"}},
	{"grok", "Grok", "grok", ".grok/config.toml",
		[]string{"mcp", "add", "--scope", "user", "atmos", "--", "atmos", "mcp"}, []string{"mcp", "remove", "--scope", "user", "atmos"}},
	{"muse", "Muse Code", "muse", ".config/muse/settings.json",
		[]string{"mcp", "add", "atmos", "--user", "--", "atmos", "mcp"}, []string{"mcp", "remove", "atmos", "--user"}},
	{"opencode", "OpenCode", "opencode", "", nil, nil},
	// Its own command is newer than Pi itself: before it, "mcp add" is a question for the model.
	{"pi", "Pi", "pi", ".pi/agent/mcp.json", nil, nil},
}

func agentList(h *Host) ([]Row, error) {
	var rows []Row
	icons := newIcons(h)
	for _, l := range links {
		if !h.Has(l.program) {
			continue
		}
		connected, err := l.connected(h)
		if err != nil {
			return nil, err
		}
		rows = append(rows, Row{"id": l.id, "name": l.label, "icon": icons.of("omarchy-agent-" + l.program), "connected": connected, "can_connect": l.file != ""})
	}
	return rows, nil
}

// moved names the variables that put an agent's files in another folder.
var moved = map[string]string{"claude": "CLAUDE_CONFIG_DIR", "codex": "CODEX_HOME", "grok": "GROK_HOME"}

// config is the path of l.file for the account that the agent is used with. Omarchy starts these
// agents as one of several, each with a folder of its own.
func (l link) config(h *Host) string {
	variable := moved[l.id]
	if variable == "" {
		return h.Home(l.file)
	}
	for _, line := range h.Environment() {
		if folder, ok := strings.CutPrefix(line, variable+"="); ok && folder != "" {
			return path.Join(folder, path.Base(l.file))
		}
	}
	const asks = "omarchy-agent-account-home"
	if h.Has(asks) {
		// It says nothing for the first account, whose files are at the usual place.
		if folder, err := h.Command(asks, l.id); err == nil && strings.TrimSpace(folder) != "" {
			return path.Join(strings.TrimSpace(folder), path.Base(l.file))
		}
	}
	return h.Home(l.file)
}

func (l link) connected(h *Host) (bool, error) {
	if l.file == "" {
		return false, nil
	}
	text, err := h.Text(l.config(h))
	if err != nil || text == "" {
		return false, err
	}
	if strings.HasSuffix(l.file, ".toml") {
		return strings.Contains(text, "[mcp_servers.atmos]"), nil
	}
	var config struct {
		McpServers map[string]json.RawMessage `json:"mcpServers"`
	}
	if err := json.Unmarshal([]byte(text), &config); err != nil {
		return false, fmt.Errorf("~/%s: %w", l.file, err)
	}
	return config.McpServers["atmos"] != nil, nil
}

func connectAgent(h *Host, a Args) (string, error) {
	for _, l := range links {
		if l.id != a.Text("id") {
			continue
		}
		if l.file == "" {
			return "", fmt.Errorf("add an MCP server in %s that runs: %s", l.label, strings.Join(serve, " "))
		}
		if !h.Has(l.program) {
			return "", fmt.Errorf("%s is not installed", l.label)
		}
		on := a.Flag("on")
		if now, err := l.connected(h); err != nil || now == on {
			return "", err
		}
		if l.add != nil {
			args := l.remove
			if on {
				args = l.add
			}
			return "", h.Run(l.program, args...)
		}
		return "", h.Edit(h.Home(l.file), func(text string) (string, error) { return withServer(text, on) })
	}
	return "", errors.New("Atmos doesn't know that agent")
}

// withServer changes only Atmos's entry of a JSON file with mcpServers.
func withServer(text string, on bool) (string, error) {
	config := map[string]json.RawMessage{}
	if strings.TrimSpace(text) != "" {
		if err := json.Unmarshal([]byte(text), &config); err != nil {
			return "", fmt.Errorf("the file is not plain JSON, so it was left alone: %w", err)
		}
	}
	servers := map[string]json.RawMessage{}
	if config["mcpServers"] != nil {
		if err := json.Unmarshal(config["mcpServers"], &servers); err != nil {
			return "", fmt.Errorf("mcpServers: %w", err)
		}
	}
	delete(servers, "atmos")
	if on {
		servers["atmos"], _ = json.Marshal(map[string]any{"command": serve[0], "args": serve[1:]})
	}
	config["mcpServers"], _ = json.Marshal(servers)
	out, err := json.MarshalIndent(config, "", "  ")
	return string(out) + "\n", err
}
