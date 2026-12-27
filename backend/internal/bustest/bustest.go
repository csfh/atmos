// Package bustest has a D-Bus of a test's own.
package bustest

import (
	"bufio"
	"fmt"
	"os"
	"os/exec"
	"strings"
	"testing"
)

// config knows of no services. With those of the system, a call to one that isn't there would start it for real, and
// some take over from the one that runs in the session of whoever runs the test.
const config = `<busconfig>
  <type>session</type>
  <listen>%s</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>`

// Start runs one until the test is over. Whoever connects finds it by its address.
func Start(t *testing.T) (address string, restart func()) {
	t.Helper()
	dir, err := os.MkdirTemp("", "bus") // t.TempDir can pass the 108 bytes a socket path may have
	if err != nil {
		t.Fatal(err)
	}
	address = "unix:path=" + dir + "/s"
	if err := os.WriteFile(dir+"/config", fmt.Appendf(nil, config, address), 0o600); err != nil {
		t.Fatal(err)
	}
	var running *exec.Cmd
	stop := func() {
		_ = running.Process.Kill()
		_ = running.Wait()
	}
	start := func() {
		running = exec.Command("dbus-daemon", "--config-file="+dir+"/config", "--nofork", "--print-address")
		out, err := running.StdoutPipe()
		if err != nil {
			t.Fatal(err)
		}
		if err := running.Start(); err != nil {
			t.Skip("no dbus-daemon: ", err)
		}
		if line, err := bufio.NewReader(out).ReadString('\n'); err != nil || !strings.HasPrefix(line, "unix:") {
			t.Fatalf("dbus-daemon said %q, %v", line, err)
		}
	}
	start()
	t.Cleanup(func() { stop(); os.RemoveAll(dir) })
	return address, func() { stop(); os.Remove(dir + "/s"); start() }
}
