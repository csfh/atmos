package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// ss is only asked again when a socket that waits for others comes or goes, and not for each connection.
func TestWaitingSockets(t *testing.T) {
	root := t.TempDir()
	const head = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n"
	socket := func(address, state, inode string) string {
		return "   0: " + address + " 00000000:0000 " + state + " 00000000:00000000 00:00000000 00000000  1000        0 " + inode + " 1 0 100 0 0 10 0\n"
	}
	sign := func(tcp, udp string) string {
		t.Helper()
		dir := filepath.Join(root, "proc/net")
		if err := errors.Join(os.MkdirAll(dir, 0o755), os.WriteFile(dir+"/tcp", []byte(head+tcp), 0o644), os.WriteFile(dir+"/udp", []byte(head+udp), 0o644)); err != nil {
			t.Fatal(err)
		}
		return waiting(metric.NewHost(root, time.Now()))
	}
	web, dns := socket("0100007F:1F90", "0A", "11"), socket("00000000:0035", "07", "12")
	first := sign(web, dns)
	if first == "" {
		t.Fatal("two wait")
	}
	if got := sign(web+socket("0100007F:1F90", "01", "13"), dns+socket("0100007F:9999", "01", "14")); got != first {
		t.Errorf("a connection is no socket that waits: %q, not %q", got, first)
	}
	for what, got := range map[string]string{
		"another TCP port": sign(web+socket("00000000:0016", "0A", "15"), dns), "another UDP port": sign(web, dns+socket("00000000:14E9", "07", "16")),
		"one that is gone": sign("", dns), "another program at the same port": sign(socket("0100007F:1F90", "0A", "17"), dns),
	} {
		if got == first {
			t.Errorf("%s goes unnoticed", what)
		}
	}
}
