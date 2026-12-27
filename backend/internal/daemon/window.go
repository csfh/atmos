package daemon

import (
	"errors"
	"os"
	"path/filepath"
)

// How the window looked last, such as its colors and the room of each list, is kept for the next one, which opens like
// it. Only the window knows what the text says. It is no setting: what it says is read anew each time.

const windowLimit = 1 << 20

func (d *Daemon) windowFile() string { return filepath.Join(d.State, "window.json") }

// lastWindow is "" when there was none.
func (d *Daemon) lastWindow() string {
	if d.State == "" {
		return ""
	}
	text, _ := os.ReadFile(d.windowFile())
	return string(text)
}

func (d *Daemon) keepWindow(text string) error {
	if d.State == "" {
		return nil
	}
	if len(text) > windowLimit {
		return errors.New("that is too much to keep")
	}
	d.mu.Lock()
	defer d.mu.Unlock()
	next := d.windowFile() + ".new"
	return errors.Join(os.WriteFile(next, []byte(text), 0o600), os.Rename(next, d.windowFile()))
}
