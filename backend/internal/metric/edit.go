package metric

import (
	"crypto/sha256"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// sameFile is whether two files hold the same.
func sameFile(a, b string) (bool, error) {
	var sums [2][sha256.Size]byte
	for i, path := range []string{a, b} {
		file, err := os.Open(path)
		if err != nil {
			return false, err
		}
		sum := sha256.New()
		_, err = io.Copy(sum, file)
		_ = file.Close()
		if err != nil {
			return false, err
		}
		sum.Sum(sums[i][:0])
	}
	return sums[0] == sums[1], nil
}

// CopyInto copies a file into a directory, which it makes if there is none, and returns where the
// copy is. Nothing there is overwritten: a file of the same name stays, and the copy gets a number
// unless the two hold the same.
func (h *Host) CopyInto(dir, file string) (string, error) {
	if err := os.MkdirAll(h.Path(dir), 0o755); err != nil {
		return "", err
	}
	name := filepath.Base(file)
	ext := filepath.Ext(name)
	to := filepath.Join(dir, name)
	for n := 2; h.Exists(to); n++ {
		if same, err := sameFile(h.Path(file), h.Path(to)); err != nil || same {
			return to, err
		}
		to = filepath.Join(dir, fmt.Sprintf("%s-%d%s", strings.TrimSuffix(name, ext), n, ext))
	}
	from, err := os.Open(h.Path(file))
	if err != nil {
		return "", err
	}
	defer from.Close()
	// Under another name until it is whole, or it would be shown half copied.
	tmp, err := os.CreateTemp(h.Path(dir), "."+name+".atmos-*")
	if err != nil {
		return "", err
	}
	defer os.Remove(tmp.Name())
	_, err = io.Copy(tmp, from)
	if err = errors.Join(err, tmp.Chmod(0o644), tmp.Close()); err != nil {
		return "", err
	}
	return to, os.Rename(tmp.Name(), h.Path(to))
}

// Rename moves a file to another place on the same drive.
func (h *Host) Rename(from, to string) error { return os.Rename(h.Path(from), h.Path(to)) }

var editing keyed

// Edit changes a file from what it holds now, or from "" when there is none. Nobody sees it half
// written, and two edits of one file follow each other. An empty result removes the file.
func (h *Host) Edit(path string, change func(text string) (string, error)) error {
	file := h.Path(path)
	// A link, as dotfile managers make, stays one.
	if target, err := filepath.EvalSymlinks(file); err == nil {
		file = target
	}
	defer editing.lock(file)()
	data, err := readFile(file)
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	text, err := change(string(data))
	switch {
	case err != nil:
		return err
	case text == string(data):
		return nil
	case text == "":
		return os.Remove(file)
	}
	return Replace(file, []byte(text), 0o644)
}

// Replace writes a file whole or not at all, and keeps its permissions. A new one gets those of mode.
func Replace(path string, data []byte, mode fs.FileMode) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return err
	}
	if info, err := os.Stat(path); err == nil {
		mode = info.Mode().Perm()
	}
	tmp, err := os.CreateTemp(filepath.Dir(path), "."+filepath.Base(path)+".atmos-*")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	_, err = tmp.Write(data)
	if err = errors.Join(err, tmp.Chmod(mode), tmp.Close()); err != nil {
		return err
	}
	return os.Rename(tmp.Name(), path)
}
