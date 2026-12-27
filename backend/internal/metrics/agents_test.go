package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAgentAccounts(t *testing.T) {
	connected := func(files map[string]string) map[any]any {
		root := machine(t, "before")
		for path, text := range files {
			if err := os.MkdirAll(filepath.Dir(root+path), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(root+path, []byte(text), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		rows, err := agentList(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		on := map[any]any{}
		for _, row := range rows {
			on[row["id"]] = row["connected"]
		}
		return on
	}
	const asks = "omarchy-agent-account-home"
	atmos := `{"mcpServers": {"atmos": {}}}`
	for name, c := range map[string]struct {
		files        map[string]string
		claude, grok bool
	}{
		"one account": {nil, true, true},
		"the first of them": {map[string]string{
			"/usr/bin/" + asks: "", "/commands/" + asks + " claude": "", "/commands/" + asks + " grok": "\n",
		}, true, true},
		"others, not connected": {map[string]string{
			"/usr/bin/" + asks: "", "/commands/" + asks + " claude": "/data/work\n", "/commands/" + asks + " grok": "/data/work\n",
		}, false, false},
		"another, connected": {map[string]string{
			"/usr/bin/" + asks: "", "/commands/" + asks + " claude": "/data/work\n", "/data/work/.claude.json": atmos,
		}, true, true},
		"a folder of one's own": {map[string]string{"/environment": "HOME=/home/user CLAUDE_CONFIG_DIR=/data/own"}, false, true},
	} {
		on := connected(c.files)
		if on["claude"] != c.claude || on["grok"] != c.grok {
			t.Errorf("%s: %v", name, on)
		}
	}
}
