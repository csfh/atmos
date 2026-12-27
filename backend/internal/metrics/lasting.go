package metrics

import (
	"fmt"
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// deviceRules has what a driver forgets when the machine restarts or the device is unplugged. It is read after
// all others, as the last one that sets something counts. `atmos reset` removes it.
const (
	deviceRules  = "/etc/udev/rules.d/99-atmos.rules"
	rulesSetting = "# atmos:"
	rulesWithout = " without Atmos: "
)

// onDevice is a file of the kernel, and what to write to it.
type onDevice struct{ file, value string }

// lasting changes something now, and each time that its device is there again, by a rule for udev. was is how it is
// without Atmos: set back to that, it needs no rule. The first write that fails ends it, so a value that the driver
// refuses isn't kept for the next start.
func lasting(h *Host, setting, was, to, rule string, now ...onDevice) error {
	text, err := h.Text(deviceRules)
	if err != nil {
		return err
	}
	args := []string{deviceRules}
	for _, w := range now {
		args = append(args, w.file, w.value)
	}
	return asRoot(h, writeDevice, withRule(text, setting, was, to, rule), args...)
}

// writeDevice gets the file with the rules, and then pairs of a file of the kernel and its value.
const writeDevice = `rules=$1; shift; while [ $# -gt 1 ]; do printf %s "$2" > "$1" || exit 1; shift 2; done; cat > "$rules" && chmod 644 "$rules" && { udevadm control --reload || :; }`

// withRule is the text of the file with another rule for a setting, or without one.
func withRule(text, setting, was, to, rule string) string {
	lines := []string{removable}
	all := strings.Split(strings.TrimSpace(text), "\n")
	for i := 0; i < len(all); i++ {
		about, ok := strings.CutPrefix(all[i], rulesSetting)
		if !ok || i+1 == len(all) {
			continue
		}
		name, without, _ := strings.Cut(about, rulesWithout)
		if name == setting {
			was = without
		} else {
			lines = append(lines, all[i], all[i+1])
		}
		i++
	}
	if to != was {
		lines = append(lines, rulesSetting+setting+rulesWithout+was, rule)
	}
	return strings.Join(lines, "\n") + "\n"
}

// rule matches a device by pairs of a key and its value, and then writes to its files.
func rule(match []string, now ...onDevice) string {
	var out []string
	for pair := range slices.Chunk(match, 2) {
		out = append(out, fmt.Sprintf(`%s=="%s"`, pair[0], pair[1]))
	}
	for _, w := range now {
		out = append(out, fmt.Sprintf(`ATTR{%s}="%s"`, w.file, w.value))
	}
	return strings.Join(out, ", ")
}

var wordShape = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9._-]*$`)

// oneWord refuses what would be more than a value in the file that it is written to. Choices are only what was
// offered, but when that can't be read there is nothing to hold them against.
func oneWord(value string) error {
	if !wordShape.MatchString(value) {
		return fmt.Errorf("%q can't be set", value)
	}
	return nil
}

// dropIn is a setting of systemd: what the last file that has it says. The files of all folders are read in the
// order of their names, after the main one.
type dropIn struct {
	// file is such as systemd/journald.conf, below /etc.
	file, section, key string
	// then is the command that has the running system take it, if there is one.
	then []string
}

// ours is read after all others.
var (
	logSize     = dropIn{file: "systemd/journald.conf", section: "Journal", key: "SystemMaxUse", then: []string{"systemctl", "reload", "systemd-journald"}}
	swapFormat  = dropIn{file: "systemd/zram-generator.conf", section: "zram0", key: "compression-algorithm"}
	secureNames = dropIn{file: "systemd/resolved.conf", section: "Resolve", key: "DNSOverTLS", then: []string{"systemctl", "reload-or-restart", "systemd-resolved"}}
)

// Both get a file, and then a command for afterwards, if there is one.
const (
	writeAnd  = writeFile + ` && shift && "$@"`
	removeAnd = `rm -f "$1" && shift && "$@"`
)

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
