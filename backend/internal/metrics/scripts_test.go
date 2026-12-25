package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Of the command of an interpreter only the script is told, and nothing that may be secret.
func TestTheScriptOfAnInterpreter(t *testing.T) {
	for _, c := range []struct{ name, command, want string }{
		{"python3", "/usr/bin/python3 /usr/share/omarchy/screensaver.py --token abc", "screensaver.py"},
		{"python3", "python3 -I -m http.server 8000", "http.server"},
		{"python3", "python3 -W ignore -u /srv/shop/main.py", "shop/main.py"},
		{"python3", "python3 -c import-secret", ""},
		{"python3.12", "python3.12", ""},
		{"node", "node --require hook.js /home/user/site/index.js", "site/index.js"},
		{"node", "node -e secret", ""},
		{"bun", "bun run dev", "dev"},
		{"java", "java -Xmx2G -cp a.jar:b.jar -jar /opt/minecraft/server.jar", "minecraft/server.jar"},
		{"bash", "/usr/bin/bash --posix", ""},
		{"bash", "bash -lc secret", ""},
		{"bash", "bash /home/user/backup.sh", "backup.sh"},
		{"bash", "bash -s -- secret", ""},
		{"python3", "python3 - secret", ""},
		{"php", "php -r code secret", ""},
		{"deno", "deno run --allow-net https://me:secret@example.org/main.ts", ""},
		{"deno", "deno run -A site/main.ts", "site/main.ts"},
		{"firefox", "firefox https://example.org/secret", ""},
	} {
		root := t.TempDir()
		file := filepath.Join(root, "proc/7/cmdline")
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(strings.ReplaceAll(c.command, " ", "\x00")+"\x00"), 0o644); err != nil {
			t.Fatal(err)
		}
		if got := scriptOf(metric.NewHost(root, time.Now()), "7", c.name); got != c.want {
			t.Errorf("%s: %q, not %q", c.command, got, c.want)
		}
	}
}
