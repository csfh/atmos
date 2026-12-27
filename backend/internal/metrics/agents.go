package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"path"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// link is how an agent is told about Atmos's MCP server, and where it writes that down.
type link struct {
	known
	file        string   // in the home directory
	add, remove []string // its own command. Without one, the file is changed.
}

func init() {
	Register(Table{
		Name: "agents.installed", On: EveryAnd(10*time.Second, drawnIcons), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("icon"), FlagColumn("connected"), FlagColumn("can_connect")},
		Read:    agentList, Within: previewing + previewWithin,
	})
	Offer(Action{Name: "agents.connect", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Table: "agents.installed",
		Changes: flips("agents.connect", "id", "connected", agentList), Run: connectAgent})
}

// server is what Atmos is called among the servers of an agent.
const server = "atmos"

// serve is the command that an agent runs to reach it.
var serve = []string{"atmos", "mcp"}

// adding are the arguments for an agent's own command that adds Atmos to its servers.
func adding(args ...string) []string { return slices.Concat([]string{"mcp", "add"}, args, serve) }

func removing(args ...string) []string { return append([]string{"mcp", "remove"}, args...) }

// links are in the order of their names.
var links = []link{
	{agent("agy"), ".gemini/config/mcp_config.json",
		adding(server), removing(server)},
	{agent("claude"), ".claude.json",
		adding("--scope", "user", server, "--"), removing("--scope", "user", server)},
	{agent("codex"), ".codex/config.toml",
		adding(server, "--"), removing(server)},
	{agent("crush"), "", nil, nil},
	{agent("cursor-agent"), ".cursor/mcp.json", nil, nil},
	// Omarchy can't open this one.
	{known{"gemini", "Gemini", "gemini"}, ".gemini/settings.json",
		adding("--scope", "user", server), removing("--scope", "user", server)},
	{agent("copilot"), ".copilot/mcp-config.json",
		adding(server, "--"), removing(server)},
	{agent("grok"), ".grok/config.toml",
		adding("--scope", "user", server, "--"), removing("--scope", "user", server)},
	{agent("muse"), ".config/muse/settings.json",
		adding(server, "--user", "--"), removing(server, "--user")},
	{agent("opencode"), "", nil, nil},
	// Its own command is newer than Pi itself: before it, "mcp add" is a question for the model.
	{agent("pi"), ".pi/agent/mcp.json", nil, nil},
}

func agentList(h *Host) ([]Row, error) {
	var rows []Row
	icons := newIcons(h)
	for _, l := range links {
		if !h.Has(l.command) {
			continue
		}
		connected, err := l.connected(h)
		if err != nil {
			return nil, err
		}
		rows = append(rows, Row{"id": l.value, "name": l.label, "icon": icons.of("omarchy-agent-" + l.command), "connected": connected, "can_connect": l.file != ""})
	}
	return rows, nil
}

// moved names the variables that put an agent's files in another folder.
var moved = map[string]string{"claude": "CLAUDE_CONFIG_DIR", "codex": "CODEX_HOME", "grok": "GROK_HOME"}

// config is the path of l.file for the account that the agent is used with. Omarchy starts these
// agents as one of several, each with a folder of its own.
func (l link) config(h *Host) string {
	variable := moved[l.value]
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
		if folder, err := h.Command(asks, l.value); err == nil && strings.TrimSpace(folder) != "" {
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
		return strings.Contains(text, "[mcp_servers."+server+"]"), nil
	}
	var config struct {
		McpServers map[string]json.RawMessage `json:"mcpServers"`
	}
	if err := json.Unmarshal([]byte(text), &config); err != nil {
		return false, fmt.Errorf("~/%s: %w", l.file, err)
	}
	return config.McpServers[server] != nil, nil
}

func connectAgent(h *Host, a Args) (string, error) {
	for _, l := range links {
		if l.value != a.Text("id") {
			continue
		}
		if l.file == "" {
			return "", fmt.Errorf("add an MCP server in %s that runs: %s", l.label, strings.Join(serve, " "))
		}
		if !h.Has(l.command) {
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
			return "", h.Run(l.command, args...)
		}
		return "", h.Edit(l.config(h), func(text string) (string, error) { return withServer(text, on) })
	}
	return "", errors.New("Atmos doesn't know that agent")
}

// withServer changes only Atmos's entry of a JSON file with mcpServers.
func withServer(text string, on bool) (string, error) {
	if strings.TrimSpace(text) == "" {
		text = "{\n}\n"
	}
	var config struct {
		McpServers map[string]json.RawMessage `json:"mcpServers"`
	}
	if err := json.Unmarshal([]byte(text), &config); err != nil {
		return "", fmt.Errorf("the file is not plain JSON, so it was left alone: %w", err)
	}
	var own any
	if on {
		own = map[string]any{"command": serve[0], "args": serve[1:]}
	}
	return withJSON(text, own, "mcpServers", server)
}
