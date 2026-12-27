package metric

import (
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

// askWithin is how long a command or service may take to answer.
const askWithin = 1500 * time.Millisecond

type answer struct {
	once  sync.Once
	value any
	err   error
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

// Command returns what a program prints.
func (h *Host) Command(name string, args ...string) (string, error) {
	return h.Slow(askWithin, name, args...)
}

// Slow is Command for a program that may take longer. Its metric needs a Within too.
func (h *Host) Slow(within time.Duration, name string, args ...string) (string, error) {
	line := strings.Join(append([]string{name}, args...), " ")
	return ask(h, "command "+line, func() (string, error) {
		if h.root != "" {
			out, err := os.ReadFile(filepath.Join("/", h.root, "commands", strings.ReplaceAll(line, "/", "_")))
			return string(out), err
		}
		return h.run(Do{Name: name, Args: args, Within: within})
	})
}
