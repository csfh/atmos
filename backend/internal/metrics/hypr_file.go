package metrics

import (
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func luaValue(v any) string {
	switch v := v.(type) {
	case string:
		return luaText(v)
	case float64:
		return decimal(v)
	}
	return fmt.Sprint(v)
}

func luaText(s string) string {
	return `"` + strings.NewReplacer(`\`, `\\`, `"`, `\"`, "\n", `\n`, "\r", `\r`, "\x00", "").Replace(s) + `"`
}

// configure makes code the line for a setting, and "" removes it. Hyprland reloads by itself. If
// it doesn't end up as applied says, the line goes back to what it was: Hyprland says nothing
// useful about a line that it refuses. applied is nil for what it doesn't tell, such as an environment variable.
func configure(h *Host, setting, code string, applied func(*Host) bool) error {
	was, err := setHyprLine(h, setting, code)
	if err != nil {
		return err
	}
	if err := loadHyprFile(h); err != nil {
		_, back := setHyprLine(h, setting, was)
		return errors.Join(err, back)
	}
	if applied == nil || h.Await(500*time.Millisecond, applied) {
		return nil
	}
	// Somebody may have turned automatic reloading off.
	var said string
	_ = h.Fresh().Hyprland("reload", &said)
	if h.Await(2500*time.Millisecond, applied) {
		return nil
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
		lines, line := linesOf(text), ""
		if code != "" {
			line = code + hyprMark + setting
		}
		sets := func(l string) bool { return strings.HasSuffix(l, hyprMark+setting) }
		if at := slices.IndexFunc(lines, sets); at >= 0 {
			was = strings.TrimSuffix(lines[at], hyprMark+setting)
		}
		return fileOf(gapsRemovable(withLine(lines, sets, line))), nil
	})
	return was, err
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

// Mend brings what an older Atmos wrote up to date, and says what it changed, if anything.
func Mend(h *Host) (string, error) {
	said := ""
	err := h.Edit(h.Home(hyprFile), func(text string) (string, error) {
		if text == "" {
			return "", nil
		}
		lines := linesOf(text)
		now := gapsRemovable(slices.Clone(lines))
		if slices.Equal(now, lines) {
			return text, nil
		}
		said = "Updated ~/" + hyprFile + ", so that Omarchy's shortcut removes window gaps."
		return fileOf(now), nil
	})
	return said, err
}
