package metric

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"syscall"
)

func (h *Host) pretend(line, input string) (string, error) {
	root := filepath.Join("/", h.root)
	did, err := os.OpenFile(filepath.Join(root, "did"), os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o600)
	if err != nil {
		return "", err
	}
	defer did.Close()
	if _, err := fmt.Fprintln(did, line); err != nil {
		return "", err
	}
	for l := range strings.Lines(input) {
		if _, err := fmt.Fprintln(did, "  < "+strings.TrimRight(l, "\n")); err != nil {
			return "", err
		}
	}
	effects := filepath.Join(root, "effects", strings.ReplaceAll(strings.TrimSpace(line), "/", "_"))
	err = filepath.WalkDir(effects, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		rel, _ := filepath.Rel(effects, path)
		if len(data) == 0 {
			return os.Remove(filepath.Join(root, rel))
		}
		return Replace(filepath.Join(root, rel), data, 0o644)
	})
	if errors.Is(err, fs.ErrNotExist) || errors.Is(err, syscall.ENAMETOOLONG) { // one that long has no effects there
		err = nil
	}
	return "", err
}

// Did is what a test root was asked to run.
func (h *Host) Did() []string {
	data, _ := os.ReadFile(filepath.Join("/", h.root, "did"))
	return strings.Split(strings.TrimSpace(string(data)), "\n")
}

func (h *Host) fixture(s Service) (Objects, error) {
	data, err := os.ReadFile(filepath.Join("/", h.root, "dbus", string(s)+".json"))
	if errors.Is(err, fs.ErrNotExist) {
		return nil, s.stopped()
	}
	if err != nil {
		return nil, err
	}
	var out Objects
	err = json.Unmarshal(data, &out)
	return out, err
}

// Pretending is whether this is a test root, where commands don't run and nothing reacts.
func (h *Host) Pretending() bool { return h.root != "" }
