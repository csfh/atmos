package metrics

import (
	"cmp"
	"fmt"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// shareFile has the settings of the portal, which programs ask to share the screen.
const shareFile = ".config/hypr/xdph.conf"

func init() {
	Register(Choice{
		Name: "capture.share_rate", On: Files(polled, shareFile), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options(byDefault, "As fast as it goes", "15", "15 per second", "30", "30 per second", "60", "60 per second")
			now, err := shareOption(h, "max_fps")
			return withOption(all, cmp.Or(now, byDefault), now+" per second"), err
		},
		Read: func(h *Host) (string, error) {
			now, err := shareOption(h, "max_fps")
			return cmp.Or(now, byDefault), err
		},
		Write: func(h *Host, to string) error {
			if to == byDefault {
				return setShareOption(h, "max_fps", "")
			}
			if err := oneWord(to); err != nil {
				return err
			}
			return setShareOption(h, "max_fps", to)
		},
	})
	Register(Toggle{
		Name: "capture.remember_share", On: Files(polled, shareFile), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			now, err := shareOption(h, "allow_token_by_default")
			return now == "true" || now == "1", err
		},
		Write: func(h *Host, on bool) error {
			return setShareOption(h, "allow_token_by_default", strconv.FormatBool(on))
		},
	})
}

// shareLines finds the part of the portal's file that is about sharing the screen: from the line after its brace to
// the one that closes it.
func shareLines(text string) (lines []string, from, to int) {
	if text = strings.TrimRight(text, "\n"); text != "" {
		lines = strings.Split(text, "\n")
	}
	from = slices.IndexFunc(lines, func(l string) bool {
		return strings.HasPrefix(strings.TrimSpace(l), "screencopy") && strings.Contains(l, "{")
	}) + 1
	if from == 0 {
		return lines, 0, 0
	}
	to = slices.IndexFunc(lines[from:], func(l string) bool { return strings.HasPrefix(strings.TrimSpace(l), "}") })
	if to < 0 {
		return lines, from, len(lines)
	}
	return lines, from, from + to
}

func shareOption(h *Host, option string) (string, error) {
	text, err := h.Text(h.Home(shareFile))
	lines, from, to := shareLines(text)
	found := ""
	for _, l := range lines[from:to] {
		l, _, _ = strings.Cut(l, "#")
		if key, value, ok := strings.Cut(l, "="); ok && strings.TrimSpace(key) == option {
			found = strings.TrimSpace(value)
		}
	}
	return found, err
}

// setShareOption writes it down and starts the portal again, which only then reads it.
func setShareOption(h *Host, option, value string) error {
	err := h.Edit(h.Home(shareFile), func(text string) (string, error) {
		lines, from, to := shareLines(text)
		if from == 0 {
			lines = append(lines, "screencopy {", "}")
			from, to = len(lines)-1, len(lines)-1
		}
		var part []string
		for _, l := range lines[from:to] {
			if key, _, ok := strings.Cut(l, "="); !ok || strings.TrimSpace(key) != option {
				part = append(part, l)
			}
		}
		if value != "" {
			part = append(part, fmt.Sprintf("    %s = %s", option, value))
		}
		return strings.Join(slices.Concat(lines[:from], part, lines[to:]), "\n") + "\n", nil
	})
	if err != nil {
		return err
	}
	return h.Run("systemctl", "--user", "try-restart", "xdg-desktop-portal-hyprland.service")
}
