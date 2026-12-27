package daemon

import (
	"errors"
	"net"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestOnlyOneDaemonHoldsASocket(t *testing.T) {
	socket := filepath.Join(t.TempDir(), "deeper", "s")
	first, err := Lock(socket)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Lock(socket); !errors.Is(err, ErrRunning) {
		t.Fatalf("a second gave %v", err)
	}
	first.Close()
	if again, err := Lock(socket); err != nil {
		t.Fatal(err)
	} else {
		again.Close()
	}
}

func TestASocketLeftByACrashIsReplaced(t *testing.T) {
	socket := filepath.Join(t.TempDir(), "s")
	if err := os.WriteFile(socket, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	ctx := t.Context()
	go func() { _ = (&Daemon{}).Run(ctx, socket) }()
	for range 500 {
		if conn, err := net.Dial("unix", socket); err == nil {
			conn.Close()
			return
		}
		time.Sleep(2 * time.Millisecond)
	}
	t.Fatal("never listened")
}
