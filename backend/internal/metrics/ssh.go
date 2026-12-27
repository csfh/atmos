package metrics

import (
	"fmt"
	"path/filepath"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "security.ssh_server", On: Every(5 * time.Second), Keep: NoHistory,
		Read: sshServer,
		Write: func(h *Host, on bool) error {
			return asking(h, "systemctl", map[bool]string{true: "enable", false: "disable"}[on], "--now", "sshd.service")
		},
	})
	Register(Text{Name: "security.ssh_command", On: Every(5 * time.Second), Keep: NoHistory, Read: sshCommand})
	Register(Text{Name: "security.ssh_sign_in", On: Every(5 * time.Second), Keep: NoHistory, Read: sshSignIn})
}

// sshSignIn is what somebody needs to sign in over SSH, by what sshd is told. It says so itself only to the
// administrator.
func sshSignIn(h *Host) (string, error) {
	if _, err := sshServer(h); err != nil {
		return "", err
	}
	// What counts when nothing is said.
	told := sshRules{"passwordauthentication": "yes", "kbdinteractiveauthentication": "yes", "usepam": "no", "pubkeyauthentication": "yes", "authenticationmethods": "any"}
	said := sshRules{}
	if err := said.read(h, "/etc/ssh/sshd_config", false, 0); err != nil {
		return "", err
	}
	for rule, value := range said {
		told[rule] = value
	}
	// PAM asks for the password in questions of its own.
	password := told["passwordauthentication"] != "no" || told["kbdinteractiveauthentication"] != "no" && told["usepam"] == "yes"
	key := told["pubkeyauthentication"] != "no"
	switch {
	case told[apart] != "" || told["authenticationmethods"] != "any":
		return "Set in sshd_config", nil
	case password && key:
		return "Password or key", nil
	case password:
		return "Password only", nil
	case !key:
		return "Set in sshd_config", nil
	}
	if files := told["authorizedkeysfile"]; files != "" && files != ".ssh/authorized_keys" {
		return "Key only", nil
	}
	return keysAdded(h)
}

// keysAdded is how many keys may sign in.
func keysAdded(h *Host) (string, error) {
	text, err := h.Text(h.Home(".ssh/authorized_keys"))
	if err != nil {
		return "", err
	}
	keys := 0
	for line := range strings.Lines(text) {
		if line = strings.TrimSpace(line); line != "" && line[0] != '#' {
			keys++
		}
	}
	switch keys {
	case 0:
		return "Key only · no key added", nil
	case 1:
		return "Key only · 1 key added", nil
	}
	return fmt.Sprintf("Key only · %d keys added", keys), nil
}

// sshRules is what the settings of sshd say, by their names in lower case.
type sshRules map[string]string

// apart is told when some who sign in have rules of their own.
const apart = "match"

// read adds what a file says, and those that it includes. The first word on something is the one that counts,
// except for what is only for some: after a Match, up to the end of the file or the next.
func (r sshRules) read(h *Host, file string, some bool, deep int) error {
	if deep > 16 { // as many as sshd follows
		return nil
	}
	text, err := h.Text(file)
	if err != nil {
		return err
	}
	for line := range strings.Lines(text) {
		line, _, _ = strings.Cut(strings.TrimSpace(line), " #")
		end := strings.IndexAny(line, " \t=")
		if end < 1 || line[0] == '#' {
			continue
		}
		rule, value := strings.ToLower(line[:end]), strings.ReplaceAll(strings.Trim(line[end:], " \t="), `"`, "")
		switch rule {
		case "match":
			some = !strings.EqualFold(value, "all")
		case "include":
			for _, pattern := range strings.Fields(value) {
				if err := r.include(h, pattern, some, deep+1); err != nil {
					return err
				}
			}
		case "challengeresponseauthentication": // its older name
			rule = "kbdinteractiveauthentication"
			fallthrough
		case "passwordauthentication", "kbdinteractiveauthentication", "pubkeyauthentication", "authenticationmethods", "usepam", "authorizedkeysfile":
			if some {
				r[apart] = "yes"
			} else if r[rule] == "" {
				if rule != "authorizedkeysfile" {
					value = strings.ToLower(value)
				}
				r[rule] = value
			}
		}
	}
	return nil
}

func sshServer(h *Host) (bool, error) {
	state, err := unitProperty(h, "sshd.service", "LoadState")
	if err == nil && state != "loaded" {
		return false, Absent("OpenSSH is not installed")
	}
	active, err := unitProperty(h, "sshd.service", "ActiveState")
	return active == "active", err
}

// sshCommand is what to run on another machine to sign in to this one.
func sshCommand(h *Host) (string, error) {
	switch on, err := sshServer(h); {
	case err != nil:
		return "", err
	case !on:
		return "", Absent("SSH server is off")
	}
	address, err := networkField(h, "prefsrc")
	if err != nil {
		return "", err
	}
	account, err := passwd(h)
	if err != nil {
		return "", err
	}
	// Which port it has is only told to the administrator, but not where it listens. It has its own mostly.
	ports, _ := listening(h)
	const usual = 22.0
	port := 0.0
	for _, row := range ports {
		at, _ := row["port"].(float64)
		if (row["service"] == "sshd" || row["program"] == "sshd") && row["open"] == true && port != usual {
			port = at
		}
	}
	command := "ssh "
	if port != 0 && port != usual {
		command += fmt.Sprintf("-p %.0f ", port)
	}
	return command + account[0] + "@" + address, nil
}

// include reads the files that a pattern stands for, in the order of their names.
func (r sshRules) include(h *Host, pattern string, some bool, deep int) error {
	if !filepath.IsAbs(pattern) {
		pattern = filepath.Join("/etc/ssh", pattern)
	}
	dir, names := filepath.Split(pattern)
	all, err := h.List(filepath.Clean(dir))
	if err != nil {
		return err
	}
	for _, name := range all {
		if fits, _ := filepath.Match(names, name); !fits || name[0] == '.' && names[0] != '.' {
			continue
		}
		if err := r.read(h, filepath.Join(dir, name), some, deep); err != nil {
			return err
		}
	}
	return nil
}
