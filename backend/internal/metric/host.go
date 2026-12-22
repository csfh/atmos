package metric

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

// askWithin is how long a command or service may take to answer.
const askWithin = 1500 * time.Millisecond

// Host is the machine as one round of callbacks sees it. A file, command or service is asked once
// per round however many metrics use it, so they all describe the same moment.
//
// Under a root other than "", which is for tests, nothing real is reached: commands answer from
// commands/ and services from dbus/ inside it.
type Host struct {
	Now        time.Time
	root       string
	bus        *bus
	collecting func() (bool, error)

	mu      sync.Mutex
	answers map[string]*answer
}

type answer struct {
	once  sync.Once
	value any
	err   error
}

// NewHost starts a round. Paths are read under root.
func NewHost(root string, now time.Time) *Host {
	if root != "" {
		if abs, err := filepath.Abs(root); err == nil {
			root = abs
		}
	}
	return &Host{Now: now, root: root, answers: map[string]*answer{}}
}

func ask[T any](h *Host, question string, find func() (T, error)) (T, error) {
	h.mu.Lock()
	a := h.answers[question]
	if a == nil {
		a = &answer{}
		h.answers[question] = a
	}
	h.mu.Unlock()
	a.once.Do(func() { a.value, a.err = find() })
	v, _ := a.value.(T)
	return v, a.err
}

// File returns the contents of an absolute path. Callbacks share it, so they must not change it.
func (h *Host) File(path string) ([]byte, error) {
	return ask(h, "file "+path, func() ([]byte, error) { return os.ReadFile(filepath.Join("/", h.root, path)) })
}

// Command returns what a program prints.
func (h *Host) Command(name string, args ...string) (string, error) {
	line := strings.Join(append([]string{name}, args...), " ")
	return ask(h, "command "+line, func() (string, error) {
		if h.root != "" {
			out, err := os.ReadFile(filepath.Join("/", h.root, "commands", strings.ReplaceAll(line, "/", "_")))
			return string(out), err
		}
		ctx, cancel := context.WithTimeout(context.Background(), askWithin)
		defer cancel()
		cmd := exec.CommandContext(ctx, name, args...)
		cmd.Env = append(os.Environ(), "LC_ALL=C")
		cmd.WaitDelay = 100 * time.Millisecond
		var problem bytes.Buffer
		cmd.Stderr = &problem
		out, err := cmd.Output()
		switch {
		case err == nil:
			return string(out), nil
		case errors.Is(err, exec.ErrNotFound):
			return "", Absent(name + " is not installed")
		case ctx.Err() != nil:
			return "", fmt.Errorf("%s did not answer", name)
		}
		if first, _, _ := strings.Cut(strings.TrimSpace(problem.String()), "\n"); first != "" {
			return "", fmt.Errorf("%s: %s", name, first)
		}
		return "", fmt.Errorf("%s: %w", name, err)
	})
}

// Collecting is whether atmosd reads in the background for its history.
func (h *Host) Collecting() (bool, error) {
	if h.collecting == nil {
		return false, Absent("this atmosd keeps no history")
	}
	return h.collecting()
}

// SetCollecting answers Collecting in tests.
func (h *Host) SetCollecting(f func() (bool, error)) { h.collecting = f }

func (h *Host) fixture(s Service) (Objects, error) {
	data, err := os.ReadFile(filepath.Join("/", h.root, "dbus", string(s)+".json"))
	if err != nil {
		return nil, err
	}
	var out Objects
	return out, json.Unmarshal(data, &out)
}

// Absent is the error for something this machine doesn't have. It is reported as unavailable,
// not as a failure.
func Absent(what string) error { return absent(what) }

type absent string

func (a absent) Error() string { return string(a) }
