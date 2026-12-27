package daemon

import (
	"net"
	"path/filepath"
	"testing"
	"time"
)

func TestSystemdHearsThatItIsWell(t *testing.T) {
	to := filepath.Join(t.TempDir(), "n")
	systemd, err := net.ListenUnixgram("unixgram", &net.UnixAddr{Name: to, Net: "unixgram"})
	if err != nil {
		t.Fatal(err)
	}
	defer systemd.Close()
	t.Setenv("NOTIFY_SOCKET", to)
	start(t, &Daemon{Pulse: 5 * time.Millisecond}, 0)
	_ = systemd.SetReadDeadline(time.Now().Add(10 * time.Second))
	said := make([]byte, 64)
	for range 2 {
		n, err := systemd.Read(said)
		if err != nil || string(said[:n]) != "WATCHDOG=1" {
			t.Fatalf("%q, %v", said[:n], err)
		}
	}
}
