package metric

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
)

// Home is a path in the user's home directory.
func (h *Host) Home(rel string) string {
	if h.root != "" {
		return filepath.Join("/home/user", rel)
	}
	return filepath.Join(os.Getenv("HOME"), rel)
}

// Path is where a path really is, for what only takes real ones.
func (h *Host) Path(path string) string { return filepath.Join("/", h.root, path) }

// List returns the names in a directory, in order. One that isn't there is empty.
func (h *Host) List(dir string) ([]string, error) {
	return ask(h, "list "+dir, func() ([]string, error) {
		entries, err := os.ReadDir(h.Path(dir))
		if errors.Is(err, fs.ErrNotExist) {
			return nil, nil
		}
		names := make([]string, len(entries))
		for i, e := range entries {
			names[i] = e.Name()
		}
		return names, err
	})
}

// Exists is whether there is anything at path.
func (h *Host) Exists(path string) bool {
	_, err := os.Stat(h.Path(path))
	return err == nil
}

// IsFolder is whether there is a folder at an absolute path.
func (h *Host) IsFolder(path string) bool {
	is, err := os.Stat(h.Path(path))
	return err == nil && is.IsDir()
}

// Nearest is a folder, or the nearest one above it while that isn't there.
func (h *Host) Nearest(folder string) string {
	for filepath.IsAbs(folder) && folder != "/" && !h.IsFolder(folder) {
		folder = filepath.Dir(folder)
	}
	return folder
}

// Text is a file's contents, or "" when there is no such file.
func (h *Host) Text(path string) (string, error) {
	b, err := h.File(path)
	if errors.Is(err, fs.ErrNotExist) {
		return "", nil
	}
	return string(b), err
}

// File returns the contents of an absolute path. Callbacks share it, so they must not change it.
func (h *Host) File(path string) ([]byte, error) {
	return ask(h, "file "+path, func() ([]byte, error) { return readFile(filepath.Join("/", h.root, path)) })
}

// readFile is os.ReadFile for a path that somebody may have typed: a device or a pipe may never end, or never begin.
func readFile(path string) ([]byte, error) {
	switch info, err := os.Stat(path); {
	case err != nil:
		return nil, err
	case !info.Mode().IsRegular() && !info.IsDir():
		return nil, &fs.PathError{Op: "read", Path: path, Err: errors.New("it isn't a file")}
	}
	return os.ReadFile(path)
}
