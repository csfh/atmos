package snapshot

import (
	"bufio"
	"encoding/json"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"time"
)

type Store struct {
	mu       sync.RWMutex
	root     string
	backend  string
	settings map[string]any
}

func NewStore(backend, root string) *Store {
	s := &Store{
		root:     root,
		backend:  backend,
		settings: defaultSettings(),
	}
	s.loadPersisted()
	return s
}

func defaultSettings() map[string]any {
	return map[string]any{
		// Look / Appearance / Windows / Workspaces / Bar / Notifications
		"theme":             "tokyo-night",
		"darkMode":          true,
		"accentColor":       "blue",
		"gapsIn":            6,
		"gapsOut":           12,
		"borderSize":        2,
		"rounding":          10,
		"blurEnabled":       true,
		"blurSize":          6,
		"animationsEnabled": true,
		"layout":            "dwindle",
		"barPosition":       "top",
		"barHeight":         32,
		"barTransparent":    true,
		"notifications":     true,
		"dnd":               false,
		"fontFamily":        "JetBrains Mono",
		"fontSize":          11,
		// Input / Accessibility
		"naturalScroll":    true,
		"tapToClick":       true,
		"sensitivity":      0.0,
		"repeatRate":       40,
		"repeatDelay":      300,
		"kbLayout":         "us",
		"reduceMotion":     false,
		"highContrast":     false,
		// Device / Power / Idle / Sound / Network / Bluetooth
		"powerProfile":     "balanced",
		"idleDimSec":       180,
		"idleLockSec":      300,
		"idleSuspendSec":   900,
		"nightLight":       false,
		"nightLightTemp":   4200,
		"volume":           65,
		"muted":            false,
		"micMuted":         false,
		"wifiEnabled":      true,
		"bluetoothEnabled": true,
		// Defaults / Apps / System
		"defaultBrowser":  "chromium",
		"defaultTerminal": "ghostty",
		"defaultEditor":   "nvim",
		"autoUpdate":      true,
		"firewallEnabled": true,
		"sshEnabled":      false,
		"hostname":        readHostname(),
		"user":            os.Getenv("USER"),
	}
}

func (s *Store) stateFile() string {
	if s.root != "" {
		return filepath.Join(s.root, "atmos-settings.json")
	}
	cfg, err := os.UserConfigDir()
	if err != nil {
		return ""
	}
	return filepath.Join(cfg, "atmos", "settings.json")
}

func (s *Store) loadPersisted() {
	path := s.stateFile()
	if path == "" {
		return
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return
	}
	var saved map[string]any
	if json.Unmarshal(data, &saved) == nil {
		for k, v := range saved {
			s.settings[k] = v
		}
	}
}

func (s *Store) persistLocked() {
	path := s.stateFile()
	if path == "" {
		return
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return
	}
	data, err := json.MarshalIndent(s.settings, "", "  ")
	if err != nil {
		return
	}
	tmp := path + ".tmp"
	if os.WriteFile(tmp, data, 0o644) == nil {
		_ = os.Rename(tmp, path)
	}
}

func (s *Store) Snapshot(group string) map[string]any {
	s.mu.RLock()
	defer s.mu.RUnlock()

	copyMap := make(map[string]any, len(s.settings))
	for k, v := range s.settings {
		copyMap[k] = v
	}
	return map[string]any{
		"group":     group,
		"sampledAt": time.Now().UnixMilli(),
		"settings":  copyMap,
		"live":      readLiveMetrics(),
		"host":      readHostInfo(),
	}
}

func (s *Store) Set(key string, value any) map[string]any {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.settings[key] = value
	s.persistLocked()
	return map[string]any{
		"key":   key,
		"value": value,
		"saved": true,
	}
}

func (s *Store) Display(kind string) map[string]any {
	return map[string]any{
		"kind":      kind,
		"sampledAt": time.Now().UnixMilli(),
		"tookMs":    1,
		"live":      readLiveMetrics(),
		"host":      readHostInfo(),
	}
}

func readHostname() string {
	h, err := os.Hostname()
	if err != nil {
		return "omarchy"
	}
	return h
}

func readHostInfo() map[string]any {
	return map[string]any{
		"hostname": readHostname(),
		"os":       runtime.GOOS,
		"arch":     runtime.GOARCH,
		"cpus":     runtime.NumCPU(),
		"kernel":   readFirstLine("/proc/version"),
		"uptime":   readUptimeSec(),
	}
}

func readLiveMetrics() map[string]any {
	memTotalKB, memAvailKB := readMemInfo()
	load1, load5, load15 := readLoadAvg()
	return map[string]any{
		"cpuCores":     runtime.NumCPU(),
		"load1":        load1,
		"load5":        load5,
		"load15":       load15,
		"memTotalMB":   memTotalKB / 1024,
		"memUsedMB":    (memTotalKB - memAvailKB) / 1024,
		"memAvailMB":   memAvailKB / 1024,
		"uptimeSec":    readUptimeSec(),
		"sampledAtMs":  time.Now().UnixMilli(),
	}
}

func readMemInfo() (totalKB, availKB int64) {
	f, err := os.Open("/proc/meminfo")
	if err != nil {
		return 16384 * 1024, 8192 * 1024
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	for sc.Scan() {
		fields := strings.Fields(sc.Text())
		if len(fields) < 2 {
			continue
		}
		v, err := strconv.ParseInt(fields[1], 10, 64)
		if err != nil {
			continue
		}
		switch fields[0] {
		case "MemTotal:":
			totalKB = v
		case "MemAvailable:":
			availKB = v
		}
	}
	return totalKB, availKB
}

func readLoadAvg() (l1, l5, l15 float64) {
	b, err := os.ReadFile("/proc/loadavg")
	if err != nil {
		return 0, 0, 0
	}
	fields := strings.Fields(string(b))
	if len(fields) >= 3 {
		l1, _ = strconv.ParseFloat(fields[0], 64)
		l5, _ = strconv.ParseFloat(fields[1], 64)
		l15, _ = strconv.ParseFloat(fields[2], 64)
	}
	return l1, l5, l15
}

func readUptimeSec() float64 {
	b, err := os.ReadFile("/proc/uptime")
	if err != nil {
		return 0
	}
	fields := strings.Fields(string(b))
	if len(fields) >= 1 {
		v, _ := strconv.ParseFloat(fields[0], 64)
		return v
	}
	return 0
}

func readFirstLine(path string) string {
	b, err := os.ReadFile(path)
	if err != nil {
		return ""
	}
	line := strings.TrimSpace(strings.SplitN(string(b), "\n", 2)[0])
	if len(line) > 80 {
		line = line[:80]
	}
	return line
}
