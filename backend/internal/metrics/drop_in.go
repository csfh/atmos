package metrics

import (
	"fmt"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// dropIn is a setting of systemd: what the last file that has it says. The files of all folders are read in the
// order of their names, after the main one.
type dropIn struct {
	// file is such as systemd/journald.conf, below /etc.
	file, section, key string
	// then is the command that has the running system take it, if there is one.
	then []string
}

func (d dropIn) ours() string { return "/etc/" + d.file + ".d/zz-atmos.conf" }

func (d dropIn) read(h *Host) (string, error) {
	main, err := h.Text("/etc/" + d.file)
	if err != nil {
		return "", err
	}
	texts := []string{main}
	at := map[string]string{}
	for _, folder := range []string{"/usr/lib/", "/run/", "/etc/"} {
		names, _ := h.List(folder + d.file + ".d")
		for _, name := range names {
			if strings.HasSuffix(name, ".conf") {
				at[name] = folder + d.file + ".d/" + name // one in /etc stands in for one of its name elsewhere
			}
		}
	}
	names := make([]string, 0, len(at))
	for name := range at {
		names = append(names, name)
	}
	slices.Sort(names)
	for _, name := range names {
		text, err := h.Text(at[name])
		if err != nil {
			return "", err
		}
		texts = append(texts, text)
	}
	found := ""
	for _, text := range texts {
		section := ""
		for l := range strings.Lines(text) {
			l = strings.TrimSpace(l)
			if strings.HasPrefix(l, "[") {
				section = strings.Trim(l, "[]")
			}
			if key, value, ok := strings.Cut(l, "="); ok && section == d.section && strings.TrimSpace(key) == d.key {
				found = strings.TrimSpace(value)
			}
		}
	}
	return found, nil
}

// write sets it in a file of its own. Without a value the other files count again.
func (d dropIn) write(h *Host, value string) error {
	if err := oneWord(value); value != "" && err != nil {
		return err
	}
	args := append([]string{d.ours()}, d.then...)
	if value == "" {
		return asRoot(h, removeAnd, "", args...)
	}
	text := fmt.Sprintf(removable+"\n[%s]\n%s=%s\n", d.section, d.key, value)
	return asRoot(h, writeAnd, text, args...)
}
