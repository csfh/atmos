package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// either is the word for on, or the one for off.
func either(on bool, yes, no string) string {
	if on {
		return yes
	}
	return no
}

// trimmed is what is in a file, without the space around it.
func trimmed(h *Host, path string) (string, error) {
	text, err := h.File(path)
	return strings.TrimSpace(string(text)), err
}

func abs(v float64) float64 { return max(v, -v) }

func round(v float64, places int) float64 {
	p := math.Pow10(places)
	return math.Round(v*p) / p
}

// decimal is a number as people and programs write it, with no more digits than it has.
func decimal(v float64) string { return strconv.FormatFloat(v, 'f', -1, 64) }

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

func opt(value, label string) Option { return Option{Value: value, Label: label} }

// slowly is Run for what repaints the whole desktop.
func slowly(h *Host, name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args, Within: time.Minute})
	return err
}

// stateLine is a file in Omarchy's state that holds one word or line.
func stateLine(h *Host, rel string) (string, error) {
	return trimmed(h, h.Home(omarchyState+rel))
}

// setting reads a GNOME setting, which GTK apps follow.
func setting(h *Host, schema, key string) (string, error) {
	v, err := lineOf(h, ".config/dconf/user", "gsettings", "get", schema, key)
	return strings.Trim(v, "'"), err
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

// titled turns tokyo-night into Tokyo Night, as Omarchy's menus do.
func titled(slug string) string {
	words := strings.FieldsFunc(slug, func(r rune) bool { return r == '-' || r == '_' || r == ' ' })
	for i, w := range words {
		words[i] = strings.ToUpper(w[:1]) + w[1:]
	}
	return strings.Join(words, " ")
}

func cutLast(s, sep string) (before, after string, found bool) {
	if i := strings.LastIndex(s, sep); i >= 0 {
		return s[:i], s[i+len(sep):], true
	}
	return s, "", false
}

// says is whether any of these parts is in an error, in small letters.
func says(err error, parts ...string) bool {
	said := strings.ToLower(err.Error())
	return slices.ContainsFunc(parts, func(part string) bool { return strings.Contains(said, part) })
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

// say fills a column that may be left out, unless there is nothing to say.
func say(row Row, column, text string) {
	if text != "" {
		row[column] = text
	}
}

// nameLimit is how many characters the name of a person or a place can have, which leaves room for any.
const nameLimit = 100

func onOff(on bool) string { return either(on, "on", "off") }

// inTerminal opens an Omarchy terminal for a job that talks to the user.
func inTerminal(h *Host, command string) error {
	return h.Launch("omarchy-launch-floating-terminal-with-presentation", command)
}

var errOneLine = errors.New("enter a single line of text")

func oneLine(s string) error {
	if strings.TrimSpace(s) == "" || strings.ContainsAny(s, "\n\r\x00") {
		return errOneLine
	}
	return nil
}
