package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	// What these find goes to the clipboard.
	for name, command := range map[string][]string{
		"capture.text": {"omarchy-capture-text"}, "capture.qr": {"omarchy-capture-qr"}, "capture.color": {"hyprpicker", "-a"},
	} {
		Offer(Action{Name: name, Run: func(h *Host, _ Args) (string, error) {
			return "", h.Launch(command[0], command[1:]...)
		}})
	}
	// It can only be cleared there: the shell has all of it in memory, and writes that over what is in its file.
	Offer(Action{Name: "capture.show_clipboard", Run: func(h *Host, _ Args) (string, error) {
		return "", summon(h, "omarchy.clipboard", "clipboard")
	}})
}
