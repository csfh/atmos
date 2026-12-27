package metrics

import (
	"encoding/json"
	"fmt"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// trimmed is what is in a file, without the space around it.
func trimmed(h *Host, path string) (string, error) {
	text, err := h.File(path)
	return strings.TrimSpace(string(text)), err
}

func firstNumber(h *Host, path string) (float64, error) {
	text, err := trimmed(h, path)
	if err != nil {
		return 0, err
	}
	first, _, _ := strings.Cut(text, " ")
	v, err := strconv.ParseFloat(first, 64)
	if err != nil {
		return 0, fmt.Errorf("%s holds %q", path, text)
	}
	return v, nil
}

// line is what a command prints, without the space around it.
func line(h *Host, name string, args ...string) (string, error) {
	out, err := h.Command(name, args...)
	return strings.TrimSpace(out), err
}

// lineOf is line for a program that only says what is in a file of the user's.
func lineOf(h *Host, file, name string, args ...string) (string, error) {
	out, err := h.CommandOf(h.Home(file), name, args...)
	return strings.TrimSpace(out), err
}

func optionLines(h *Host, name string, args ...string) ([]Option, error) {
	out, err := h.Command(name, args...)
	var options []Option
	for l := range strings.Lines(out) {
		if l = strings.TrimSpace(l); l != "" {
			options = append(options, Option{Value: l, Label: l})
		}
	}
	return options, err
}

// stateLine is a file in Omarchy's state that holds one word or line.
func stateLine(h *Host, rel string) (string, error) {
	return trimmed(h, h.Home(omarchyState+rel))
}

// shown is one property of a command that prints name=value lines.
func shown(h *Host, property, name string, args ...string) (string, error) {
	out, err := h.Command(name, args...)
	if err != nil {
		return "", err
	}
	for l := range strings.Lines(out) {
		if k, v, _ := strings.Cut(strings.TrimSpace(l), "="); k == property {
			return v, nil
		}
	}
	return "", fmt.Errorf("%s doesn't report %s", name, property)
}

func unitProperty(h *Host, unit, property string) (string, error) {
	return shown(h, property, "systemctl", "show", unit, "-p", "LoadState,ActiveState,UnitFileState")
}

// setting reads a GNOME setting, which GTK apps follow.
func setting(h *Host, schema, key string) (string, error) {
	v, err := lineOf(h, ".config/dconf/user", "gsettings", "get", schema, key)
	return strings.Trim(v, "'"), err
}

// askJSON reads what a program prints as JSON.
func askJSON(h *Host, into any, name string, args ...string) error {
	out, err := h.Command(name, args...)
	if err != nil {
		return err
	}
	if err := json.Unmarshal([]byte(out), into); err != nil {
		return fmt.Errorf("%s: %w", name, err)
	}
	return nil
}
