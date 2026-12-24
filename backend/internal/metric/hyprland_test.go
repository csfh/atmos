package metric

import (
	"fmt"
	"net"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"syscall"
	"testing"
	"time"
)

// compositor listens as Hyprland does, with room for only so many that wait, and answers one after the other. What
// it returns stops it.
func compositor(t *testing.T, waiting int, answer func(asked string) string) (stop func()) {
	t.Helper()
	// The path of a socket can't be long.
	dir, err := os.MkdirTemp("", "hypr")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { os.RemoveAll(dir) })
	t.Setenv("XDG_RUNTIME_DIR", dir)
	own := filepath.Join(dir, "hypr", "a")
	if err := os.MkdirAll(own, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(own, "hyprland.lock"), fmt.Appendf(nil, "%d\nwayland-9\n", os.Getpid()), 0o600); err != nil {
		t.Fatal(err)
	}
	// Go itself lets as many wait as the system allows.
	fd, err := syscall.Socket(syscall.AF_UNIX, syscall.SOCK_STREAM, 0)
	if err != nil {
		t.Fatal(err)
	}
	if err := syscall.Bind(fd, &syscall.SockaddrUnix{Name: filepath.Join(own, ".socket.sock")}); err != nil {
		t.Fatal(err)
	}
	if err := syscall.Listen(fd, waiting); err != nil {
		t.Fatal(err)
	}
	file := os.NewFile(uintptr(fd), "socket")
	listener, err := net.FileListener(file)
	file.Close()
	if err != nil {
		t.Fatal(err)
	}
	go func() {
		for {
			conn, err := listener.Accept()
			if err != nil {
				return
			}
			asked := make([]byte, 256)
			n, _ := conn.Read(asked)
			_, _ = conn.Write([]byte(answer(string(asked[:n]))))
			conn.Close()
		}
	}()
	stop = func() { listener.Close() }
	t.Cleanup(stop)
	return stop
}

// A page of settings asks for more at once than Hyprland lets wait, and others ask it, too.
func TestHyprlandAnswersAll(t *testing.T) {
	stop := compositor(t, 1, func(asked string) string {
		time.Sleep(2 * time.Millisecond)
		return "to " + asked
	})
	var all sync.WaitGroup
	for i := range 60 {
		all.Go(func() {
			request := fmt.Sprintf("j/getoption %d", i)
			if said, err := askHyprland(request); err != nil || string(said) != "to "+request {
				t.Errorf("%s: %q, %v", request, said, err)
			}
		})
	}
	all.Wait()

	// The window shows this. Where its socket is helps nobody.
	stop()
	if _, err := askHyprland("j/monitors"); err == nil || err.Error() != "Hyprland did not answer" || strings.Contains(Why(err), "/") {
		t.Errorf("without an answer: %v", err)
	}
}
