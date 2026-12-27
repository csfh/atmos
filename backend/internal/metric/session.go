package metric

import (
	"context"
	"encoding/json"
	"os"
	"os/exec"
	"strings"
	"sync"
	"time"
)

// desktop is the environment of the user's session. atmosd starts at login, before the session
// has put its own things in it, and can outlive one session and see the next.
type desktop struct {
	mu   sync.Mutex
	read time.Time
	env  []string
	// made is what a test has in its place.
	made []string
}

var session desktop

func (s *desktop) environment() []string {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.made != nil {
		return s.made
	}
	if s.env != nil && time.Since(s.read) < 10*time.Second {
		return s.env
	}
	found := map[string]string{}
	add := func(line string) {
		if name, value, ok := strings.Cut(line, "="); ok {
			found[name] = value
		}
	}
	for _, line := range os.Environ() {
		add(line)
	}
	ctx, cancel := context.WithTimeout(context.Background(), askWithin)
	defer cancel()
	// As JSON, because the plain form is quoted for a shell.
	out, err := exec.CommandContext(ctx, "busctl", "--user", "--json=short", "get-property", "org.freedesktop.systemd1",
		"/org/freedesktop/systemd1", "org.freedesktop.systemd1.Manager", "Environment").Output()
	var manager struct{ Data []string }
	if err == nil && json.Unmarshal(out, &manager) == nil {
		for _, line := range manager.Data {
			add(line)
		}
	}
	if signature, wayland, _ := hyprland(); signature != "" {
		found["HYPRLAND_INSTANCE_SIGNATURE"] = signature
		if wayland != "" {
			found["WAYLAND_DISPLAY"] = wayland
		}
	}
	if found["OMARCHY_PATH"] == "" {
		found["OMARCHY_PATH"] = "/usr/share/omarchy"
	}
	bin := found["OMARCHY_PATH"] + "/bin"
	if !strings.Contains(":"+found["PATH"]+":", ":"+bin+":") {
		found["PATH"] += ":" + bin
	}
	found["LC_ALL"] = "C.UTF-8"
	// With these systemd watches over atmosd, and over nothing that atmosd starts.
	for _, name := range []string{"NOTIFY_SOCKET", "WATCHDOG_USEC", "WATCHDOG_PID"} {
		delete(found, name)
	}
	s.env = s.env[:0:0]
	for name, value := range found {
		s.env = append(s.env, name+"="+value)
	}
	s.read = time.Now()
	return s.env
}

// Environment is what programs of the user's session are started with, as NAME=value.
func (h *Host) Environment() []string {
	if h.root != "" {
		text, _ := h.Text("/environment")
		return strings.Fields(text)
	}
	return session.environment()
}
