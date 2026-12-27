package metrics

import (
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// asking runs a command that has the desktop ask for the password by itself.
func asking(h *Host, name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args, Within: 3 * time.Minute})
	return allowed(err)
}

// allowed puts what systemd's commands say without the password in the words of all others. They say
// the same when the prompt was closed and when the password was wrong.
func allowed(err error) error {
	if err != nil {
		said := strings.TrimSuffix(err.Error(), ".")
		if strings.HasSuffix(said, "Access denied") || strings.HasSuffix(said, "nteractive authentication required") {
			return ErrNotAllowed
		}
	}
	return err
}

// slowly is Run for what repaints the whole desktop.
func slowly(h *Host, name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args, Within: time.Minute})
	return err
}

// says is whether any of these parts is in an error, in small letters.
func says(err error, parts ...string) bool {
	said := strings.ToLower(err.Error())
	return slices.ContainsFunc(parts, func(part string) bool { return strings.Contains(said, part) })
}

// inTerminal opens an Omarchy terminal for a job that talks to the user.
func inTerminal(h *Host, command string) error {
	return h.Launch("omarchy-launch-floating-terminal-with-presentation", command)
}
