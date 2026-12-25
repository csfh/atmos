package metrics

import (
	"errors"
	"os"
	"path"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	screensaverFile = ".config/omarchy/branding/screensaver.txt"
	omarchyLogo     = omarchyShare + "logo.txt"
)

func init() {
	Register(Text{Name: "idle.screensaver_text", On: Files(5*time.Second, screensaverFile), Keep: NoHistory, Read: func(h *Host) (string, error) {
		now, err := h.Text(h.Home(screensaverFile))
		if err != nil {
			return "", err
		}
		// Without a file the screensaver has the logo as well.
		if logo, err := h.Text(omarchyLogo); err != nil || now != "" && now != logo {
			return "Custom", err
		}
		return "Omarchy logo", nil
	}})
	Offer(Action{Name: "idle.show_screensaver", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Launch("omarchy-launch-screensaver", "force")
	}})
	Offer(Action{Name: "idle.edit_screensaver", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Launch("omarchy-launch-editor", h.Home(screensaverFile))
	}})
	Offer(Action{
		Name: "idle.draw_screensaver", Takes: []Column{TextColumn("file")},
		Logs: func(_ *Host, a Args) string { return pictureName(a.Text("file")) },
		Run:  func(h *Host, a Args) (string, error) { return "", drawScreensaver(h, a.Text("file")) },
	})
	Offer(Action{
		Name: "idle.restore_screensaver", Logs: func(*Host, Args) string { return "Omarchy logo" },
		Run: func(h *Host, _ Args) (string, error) {
			logo, err := h.File(omarchyLogo)
			if err != nil {
				return "", err
			}
			return "", setScreensaver(h, string(logo))
		},
	})
}

// drawScreensaver has Omarchy make text of a picture. It does so apart from the text there is, which stays when
// that fails.
func drawScreensaver(h *Host, file string) error {
	file, err := chosen(h, file)
	if err != nil {
		return err
	}
	if !slices.Contains([]string{".png", ".svg"}, strings.ToLower(path.Ext(file))) {
		return errors.New("choose a PNG or SVG picture")
	}
	draft := h.Home(".cache/atmos/screensaver.txt")
	if err := os.MkdirAll(h.Path(path.Dir(draft)), 0o755); err != nil {
		return err
	}
	defer func() { _ = os.Remove(h.Path(draft)) }()
	// In another encoding awk writes only a part of each letter.
	if err := slowly(h, "env", "LC_ALL=C.UTF-8", "omarchy-transcode-ascii", file, draft); err != nil {
		return err
	}
	text, err := h.File(draft)
	if err != nil {
		return err
	}
	return setScreensaver(h, string(text))
}

// setScreensaver replaces the text. One that somebody may have written goes to the trash.
func setScreensaver(h *Host, text string) error {
	file := h.Home(screensaverFile)
	now, err := h.Text(file)
	if err != nil || now == text {
		return err
	}
	if logo, _ := h.Text(omarchyLogo); now != "" && now != logo {
		if err := slowly(h, "gio", "trash", file); err != nil {
			return err
		}
	}
	return h.Edit(file, func(string) (string, error) { return text, nil })
}
