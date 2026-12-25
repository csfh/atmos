package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Turned off, nothing is left that leads programs to an agent that isn't there. What isn't from Omarchy stays.
func TestTheSSHAgentIsTurnedOffWhole(t *testing.T) {
	for _, c := range []struct {
		name, file, env string
		unset, stays    bool
	}{
		{"as Omarchy sets it up", agentLine + "\n", "A=b\nSSH_AUTH_SOCK=/run/user/1000/gcr/ssh\nZ=y\n", true, false},
		{"with another agent", agentLine + "\nMORE=1\n", "SSH_AUTH_SOCK=/run/user/1000/other\n", false, true},
		{"without the file", "", "A=b\n", false, false},
	} {
		root := t.TempDir()
		file := filepath.Join(root, "home/user", agentFile)
		for path, text := range map[string]string{file: c.file, filepath.Join(root, "commands/systemctl --user show-environment"): c.env} {
			if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
				t.Fatal(err)
			}
			if text == "" {
				continue
			}
			if err := os.WriteFile(path, []byte(text), 0o600); err != nil {
				t.Fatal(err)
			}
		}
		h := metric.NewHost(root, time.Now())
		if err := stopAgent(h); err != nil {
			t.Errorf("%s: %v", c.name, err)
		}
		did := strings.Join(h.Did(), "\n")
		if !strings.Contains(did, "systemctl --user disable --now gcr-ssh-agent.socket") || strings.Contains(did, "unset-environment") != c.unset {
			t.Errorf("%s: it ran %s", c.name, did)
		}
		if _, err := os.Stat(file); (err == nil) != c.stays {
			t.Errorf("%s: the file: %v", c.name, err)
		}
	}
}
