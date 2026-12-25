package metrics

import (
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// Atmos keeps the Hyprland settings it changes in a file of its own, one line for each. It is
// loaded last, so it wins over Omarchy's and the user's, and `atmos reset` removes it whole.
const (
	hyprFile    = ".config/hypr/atmos.lua"
	hyprMain    = ".config/hypr/hyprland.lua"
	hyprRequire = `require("hypr.atmos")`
	hyprHeader  = "-- Settings changed in Atmos. `atmos reset` takes them back.\n"
	hyprMark    = " -- atmos:"
	hyprWithout = " -- without Atmos: "
)

// polled is for what doesn't say when it changes and is cheap to ask.
const polled = 2 * time.Second

func hyprToggle(name, option string) Toggle {
	return Toggle{
		Name: name, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { a, err := hyprOption(h, option); return a.flag(), err },
		Write: func(h *Host, on bool) error { return setHyprOption(h, option, on) },
	}
}

func hyprLevel(name, option string, unit Unit, low, high, step float64) Level {
	return Level{
		Name: name, Unit: unit, Min: low, Max: high, Step: step, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (float64, error) { a, err := hyprOption(h, option); return a.number(), err },
		Write: func(h *Host, v float64) error { return setHyprOption(h, option, v) },
	}
}

// hyprAnswer is what getoption says. It uses the field that the option's type has.
type hyprAnswer struct {
	Int   *float64
	Float *float64
	Bool  *bool
	Str   *string
	CSS   *string
	Vec2  []float64
}

func (a hyprAnswer) flag() bool {
	set := func(v float64) bool { return v != 0 }
	return a.Bool != nil && *a.Bool || a.number() != 0 || slices.ContainsFunc(a.Vec2, set)
}

func (a hyprAnswer) number() float64 {
	switch {
	case a.Int != nil:
		return *a.Int
	case a.Float != nil:
		return *a.Float
	case a.CSS != nil: // gaps, by side
		first, _, _ := strings.Cut(*a.CSS, " ")
		v, _ := strconv.ParseFloat(first, 64)
		return v
	}
	return 0
}

func (a hyprAnswer) text() string {
	if a.Str == nil || *a.Str == "[[EMPTY]]" {
		return ""
	}
	return *a.Str
}

// hyprOption reads an option such as general.gaps_in from the running Hyprland.
func hyprOption(h *Host, option string) (hyprAnswer, error) {
	var a hyprAnswer
	err := h.Hyprland("getoption "+strings.ReplaceAll(option, ".", ":"), &a)
	return a, err
}

func setHyprOption(h *Host, option string, value any) error {
	names := strings.Split(option, ".")
	code := luaValue(value)
	for _, name := range slices.Backward(names) {
		code = "{ " + name + " = " + code + " }"
	}
	code = "hl.config(" + code + ")"
	applied := func(h *Host) bool {
		now, err := hyprOption(h, option)
		if err != nil {
			return false
		}
		switch v := value.(type) {
		case bool:
			return now.flag() == v
		case float64:
			return abs(now.number()-v) < 0.005
		default:
			return now.text() == v
		}
	}
	// What it is without Atmos is on its line. Set back to that it needs none, which would only win over what
	// somebody writes in a file of their own later.
	line := hyprLine(h.Fresh(), option)
	_, without, _ := strings.Cut(line, hyprWithout)
	if line == "" {
		if applied(h.Fresh()) {
			return nil
		}
		if now, err := hyprOption(h.Fresh(), option); err == nil {
			without = luaValue(now.like(value))
		}
	} else if without == luaValue(value) {
		if configure(h, option, "", applied) == nil {
			return nil
		}
		without = "" // no longer, so it isn't known
	}
	if without != "" {
		code += hyprWithout + without
	}
	return configure(h, option, code, applied)
}

// like is the answer as what an option is set to.
func (a hyprAnswer) like(value any) any {
	switch value.(type) {
	case bool:
		return a.flag()
	case float64:
		return math.Round(a.number()*1000) / 1000
	}
	return a.text()
}

func abs(v float64) float64 { return max(v, -v) }

func luaValue(v any) string {
	switch v := v.(type) {
	case string:
		return luaText(v)
	case float64:
		return strconv.FormatFloat(v, 'f', -1, 64)
	}
	return fmt.Sprint(v)
}

func luaText(s string) string {
	return `"` + strings.NewReplacer(`\`, `\\`, `"`, `\"`, "\n", `\n`, "\r", `\r`, "\x00", "").Replace(s) + `"`
}

// configure makes code the line for a setting, and "" removes it. Hyprland reloads by itself. If
// it doesn't end up as applied says, the line goes back to what it was: Hyprland says nothing
// useful about a line that it refuses.
func configure(h *Host, setting, code string, applied func(*Host) bool) error {
	was, err := setHyprLine(h, setting, code)
	if err != nil {
		return err
	}
	if err := loadHyprFile(h); err != nil {
		return err
	}
	if h.Pretending() {
		return nil
	}
	began := time.Now()
	asked := false
	for time.Since(began) < 3*time.Second {
		time.Sleep(30 * time.Millisecond)
		if applied(h.Fresh()) {
			return nil
		}
		// Somebody may have turned automatic reloading off.
		if !asked && time.Since(began) > 500*time.Millisecond {
			asked = true
			var said string
			_ = h.Fresh().Hyprland("reload", &said)
		}
	}
	if _, err := setHyprLine(h, setting, was); err != nil {
		return fmt.Errorf("Hyprland didn't accept the change, and restoring the old value failed: %w", err)
	}
	return errors.New("Hyprland didn't accept the change, so the old value was restored")
}

// setHyprLine replaces a setting's line and returns the code that was there.
func setHyprLine(h *Host, setting, code string) (was string, err error) {
	err = h.Edit(h.Home(hyprFile), func(text string) (string, error) {
		if text == "" {
			text = hyprHeader
		}
		lines := strings.Split(strings.TrimRight(text, "\n"), "\n")
		at := slices.IndexFunc(lines, func(l string) bool { return strings.HasSuffix(l, hyprMark+setting) })
		if at >= 0 {
			was = strings.TrimSuffix(lines[at], hyprMark+setting)
			lines = slices.Delete(lines, at, at+1)
		} else {
			at = len(lines)
		}
		if code != "" {
			lines = slices.Insert(lines, at, code+hyprMark+setting)
		}
		return strings.Join(gapsRemovable(lines), "\n") + "\n", nil
	})
	return was, err
}

// Omarchy has a shortcut that removes the gaps, with a file that it loads before Atmos's. Lines there for what it
// changes would win over it, so it is loaded once more after them.
const (
	noGaps     = "window-no-gaps"
	noGapsFile = omarchyState + "toggles/hypr/" + noGaps + ".lua"
	noGapsLine = `pcall(dofile, os.getenv("HOME") .. "/` + noGapsFile + `")` + hyprMark + "general.no_gaps"
)

// gapOptions are what the shortcut changes, of what has a line in Atmos's file.
var gapOptions = []string{"general.gaps_in", "general.gaps_out", "general.border_size"}

func gapsRemovable(lines []string) []string {
	lines = slices.DeleteFunc(lines, func(l string) bool { return l == noGapsLine })
	ofGaps := func(l string) bool {
		return slices.ContainsFunc(gapOptions, func(option string) bool { return strings.HasSuffix(l, hyprMark+option) })
	}
	if slices.ContainsFunc(lines, ofGaps) {
		lines = append(lines, noGapsLine)
	}
	return lines
}

// Mend brings what an older Atmos wrote up to date, and says what it changed, if anything.
func Mend(h *Host) (string, error) {
	said := ""
	err := h.Edit(h.Home(hyprFile), func(text string) (string, error) {
		if text == "" {
			return "", nil
		}
		was := strings.TrimRight(text, "\n")
		now := strings.Join(gapsRemovable(strings.Split(was, "\n")), "\n")
		if now == was {
			return text, nil
		}
		said = "Updated ~/" + hyprFile + ", so that Omarchy's shortcut removes window gaps."
		return now + "\n", nil
	})
	return said, err
}

// removeGaps does what the shortcut does.
func removeGaps(h *Host, on bool) error {
	if _, err := Mend(h); err != nil {
		return err
	}
	return h.Run("omarchy-hyprland-toggle", noGaps, onOff(on))
}

// gapLevel is a size that has no effect while the gaps are removed. Who sets it wants to see it.
func gapLevel(name, option string, high float64) Level {
	level := hyprLevel(name, option, Pixels, 0, high, 1)
	set := level.Write
	level.Write = func(h *Host, v float64) error {
		if h.Exists(h.Home(noGapsFile)) {
			if err := removeGaps(h, false); err != nil {
				return err
			}
		}
		return set(h, v)
	}
	return level
}

func hyprLine(h *Host, setting string) string {
	text, _ := h.Text(h.Home(hyprFile))
	for line := range strings.Lines(text) {
		if code, ok := strings.CutSuffix(strings.TrimSpace(line), hyprMark+setting); ok {
			return code
		}
	}
	return ""
}

var requiresAtmos = regexp.MustCompile(`(?m)^\s*` + regexp.QuoteMeta(hyprRequire))

// loadHyprFile makes hyprland.lua load the file, after everything else.
func loadHyprFile(h *Host) error {
	return h.Edit(h.Home(hyprMain), func(text string) (string, error) {
		if text == "" {
			return "", Absent("~/.config/hypr/hyprland.lua is missing")
		}
		if requiresAtmos.MatchString(text) {
			return text, nil
		}
		return strings.TrimRight(text, "\n") + "\n\n" + hyprRequire + "\n", nil
	})
}
