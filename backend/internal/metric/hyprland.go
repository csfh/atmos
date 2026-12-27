package metric

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"time"
)

// hyprland finds the running one: the latest whose process still exists.
func hyprland() (signature, wayland, process string) {
	dir := filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "hypr")
	var latest time.Time
	entries, _ := os.ReadDir(dir)
	for _, e := range entries {
		lock, err := os.ReadFile(filepath.Join(dir, e.Name(), "hyprland.lock"))
		if err != nil {
			continue
		}
		pid, display, _ := strings.Cut(strings.TrimSpace(string(lock)), "\n")
		info, err := os.Stat(filepath.Join("/proc", pid))
		if err != nil || pid == "" || info.ModTime().Before(latest) {
			continue
		}
		latest, signature, wayland, process = info.ModTime(), e.Name(), strings.TrimSpace(display), pid
	}
	return signature, wayland, process
}

// HyprlandProcess is the number of its process, or "" if it doesn't run. Under a test root it is in hyprland.lock.
func (h *Host) HyprlandProcess() string {
	if h.root != "" {
		lock, _ := h.File("/hyprland.lock")
		pid, _, _ := strings.Cut(string(lock), "\n")
		return pid
	}
	_, _, pid := hyprland()
	return pid
}

// Hyprland asks the compositor something and fills into with its JSON, or with its text when into
// is a *string. Under a test root the answers are in hyprland.json, by request.
func (h *Host) Hyprland(request string, into any) error {
	data, err := ask(h, "hyprland "+request, func() ([]byte, error) {
		if h.root != "" {
			var all map[string]json.RawMessage
			data, err := h.File("/hyprland.json")
			if err == nil {
				err = json.Unmarshal(data, &all)
			}
			if err == nil && all[request] == nil {
				err = fmt.Errorf("hyprland.json has no %q", request)
			}
			return all[request], err
		}
		prefix := "j/"
		if _, text := into.(*string); text {
			prefix = "/"
		}
		return askHyprland(prefix + request)
	})
	if err != nil {
		return err
	}
	if text, ok := into.(*string); ok {
		if h.root != "" {
			return json.Unmarshal(data, text)
		}
		*text = string(data)
		return nil
	}
	if err := json.Unmarshal(data, into); err != nil {
		return fmt.Errorf("Hyprland gave an unexpected answer: %q", strings.TrimSpace(string(data)))
	}
	return nil
}

// asking holds as many as may ask Hyprland at once. A page of settings asks for more than the ten that can wait for
// it, and other programs need some of those places.
var asking = make(chan struct{}, 4)

func askHyprland(request string) ([]byte, error) {
	signature, _, _ := hyprland()
	if signature == "" {
		return nil, Absent("Hyprland is not running")
	}
	// What the system says of a socket is of no help to anybody.
	silent := errors.New("Hyprland did not answer")
	until := time.Now().Add(askWithin)
	select {
	case asking <- struct{}{}:
		defer func() { <-asking }()
	case <-time.After(askWithin):
		return nil, silent
	}
	socket := filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "hypr", signature, ".socket.sock")
	conn, err := net.DialTimeout("unix", socket, askWithin)
	// Too many others wait. It doesn't take long.
	for errors.Is(err, syscall.EAGAIN) && time.Now().Before(until) {
		time.Sleep(5 * time.Millisecond)
		conn, err = net.DialTimeout("unix", socket, askWithin)
	}
	if err != nil {
		return nil, silent
	}
	defer conn.Close()
	_ = conn.SetDeadline(until)
	if _, err := conn.Write([]byte(request)); err != nil {
		return nil, silent
	}
	var out bytes.Buffer
	if _, err := out.ReadFrom(conn); err != nil {
		return nil, silent
	}
	return out.Bytes(), nil
}
