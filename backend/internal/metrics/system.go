package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"os/user"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

var hostnameShape = regexp.MustCompile(`^[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?$`)

// formatFiles are what Omarchy knows of regional formats.
var formatFiles = []string{omarchyShare + "default/i18n/locales.json", omarchyShare + "default/i18n/regions.json", omarchyShare + "default/i18n/format-samples.json"}

func init() {
	Register(Text{
		Name: "system.hostname", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) { return trimmed(h, "/proc/sys/kernel/hostname") },
		Check: func(name string) error {
			if !hostnameShape.MatchString(name) {
				return errors.New("a name can have up to 63 letters, digits, and dashes")
			}
			return nil
		},
		Write: rename,
	})
	Register(Choice{
		Name: "system.timezone", On: Every(5 * time.Second), Keep: NoHistory,
		Find: zones,
		Read: zone,
		Write: func(h *Host, zone string) error {
			if err := asking(h, "timedatectl", "set-timezone", zone); err != nil {
				return err
			}
			// Or the clock on the bar goes on in the old one for up to a minute. There may be no bar.
			_ = h.Run("omarchy-shell", "-q", "omarchy.clock", "refresh")
			return nil
		},
	})
	Register(Toggle{
		Name: "system.network_time", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := shown(h, "NTP", "timedatectl", "show")
			return v == "yes", err
		},
		Write: func(h *Host, on bool) error { return asking(h, "timedatectl", "set-ntp", strconv.FormatBool(on)) },
	})
	Register(Text{
		Name: "system.clock", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if on, err := shown(h, "NTP", "timedatectl", "show"); err != nil {
				return "", err
			} else if on != "yes" {
				return "Set manually", nil
			}
			right, err := shown(h, "NTPSynchronized", "timedatectl", "show")
			if err != nil {
				return "", err
			}
			if right != "yes" {
				return "Not synchronized", nil
			}
			return "Synchronized", nil
		},
	})
	// It asks for the time as it starts, where it would else wait for longer after each time that it got no answer.
	Offer(Action{Name: "system.synchronize_clock", Run: func(h *Host, _ Args) (string, error) {
		return "", asking(h, "systemctl", "restart", "systemd-timesyncd.service")
	}})
	Register(Choice{
		Name: "system.language", On: Every(5 * time.Second), Keep: NoHistory,
		Find:  languages,
		Read:  language,
		Write: func(h *Host, code string) error { return asking(h, "omarchy-language", code) },
	})
	Register(Choice{
		Name: "system.formats", On: Every(5 * time.Second), Keep: NoHistory,
		Find: formats,
		Read: func(h *Host) (string, error) {
			sign := h.SignOf(append(formatFiles, h.Home(".config/uwsm/env.d/51-omarchy-region"))...)
			out, err := h.CommandWhile(sign, "omarchy-region-formats")
			return strings.TrimSpace(out), err
		},
		Write: func(h *Host, code string) error { return asking(h, "omarchy-region-formats", code) },
	})
	Register(Timeseries{
		Name: "system.uptime", Unit: Seconds, Every: 10 * time.Second, Keep: LatestOnly(),
		Read: One(func(h *Host) (float64, error) { return firstNumber(h, "/proc/uptime") }),
	})
	Register(Fact{Name: "system.omarchy", Read: func(h *Host) (string, error) { return line(h, "omarchy-version") }})
	Register(Fact{Name: "system.kernel", Read: func(h *Host) (string, error) { return trimmed(h, "/proc/sys/kernel/osrelease") }})
	Register(Fact{Name: "system.channel", Read: channel})
	Register(Text{
		Name: "system.restart_needed", On: Every(time.Minute), Keep: NoHistory,
		Read: restartNeeded,
	})
	// For who wants to start updates, but not to look for them.
	Register(Toggle{
		Name: "system.update_reminder", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			return h.Exists(h.Home(userUnits + "timers.target.wants/" + reminder + ".timer")), nil
		},
		Write: remindOfUpdates,
	})
	Offer(Action{Name: "system.update", Run: func(h *Host, _ Args) (string, error) {
		return "The update runs in a terminal window.", inTerminal(h, "omarchy-update")
	}})
	Offer(Action{Name: "system.snapshot", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-snapshot create")
	}})
	// With either boot loader it lists the snapshots, asks before it restores one, and keeps the system as it is.
	Offer(Action{Name: "system.restore_snapshot", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-snapshot restore")
	}})
	Offer(Action{Name: "system.boot_colors", Run: func(h *Host, _ Args) (string, error) {
		return "The boot and login screens now use the colors of your theme.", slowly(h, "omarchy-theme-set-splash")
	}})

	Register(Toggle{
		Name: "security.firewall", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			text, err := h.File("/etc/ufw/ufw.conf")
			return strings.Contains(string(text), "\nENABLED=yes"), err
		},
		Write: func(h *Host, on bool) error {
			if on {
				return h.Admin("ufw", "--force", "enable")
			}
			return h.Admin("ufw", "disable")
		},
	})
	Register(Toggle{
		Name: "security.ssh_server", On: Every(5 * time.Second), Keep: NoHistory,
		Read: sshServer,
		Write: func(h *Host, on bool) error {
			return asking(h, "systemctl", map[bool]string{true: "enable", false: "disable"}[on], "--now", "sshd.service")
		},
	})
	Register(Text{Name: "security.ssh_command", On: Every(5 * time.Second), Keep: NoHistory, Read: sshCommand})
	// The kernel counts what it is asked to keep out of memory in its own way; these are files.
	for name, s := range map[string]struct {
		file      string
		unit      Unit
		low, high float64
		step      float64
		also      []float64
	}{
		"tweaks.swappiness":     {"vm/swappiness", Count, 0, 200, 5, []float64{1}}, // Omarchy's
		"tweaks.cache_pressure": {"vm/vfs_cache_pressure", Count, 10, 500, 10, nil},
		// These are 0 while the limit is a number of bytes, as Omarchy has it.
		"tweaks.dirty_ratio":      {"vm/dirty_ratio", Percent, 1, 80, 1, []float64{0}},
		"tweaks.dirty_background": {"vm/dirty_background_ratio", Percent, 1, 50, 1, []float64{0}},
		"tweaks.file_watches":     {"fs/inotify/max_user_watches", Count, 65536, 2097152, 65536, nil},
	} {
		Register(Level{
			Name: name, Unit: s.unit, Min: s.low, Max: s.high, Step: s.step, Also: s.also, On: Every(5 * time.Second), Keep: NoHistory,
			Read: func(h *Host) (float64, error) { return firstNumber(h, "/proc/sys/"+s.file) },
			Write: func(h *Host, v float64) error {
				if v < s.low && v == 0 {
					return unsetKernel(h, s.file)
				}
				return setKernel(h, s.file, luaValue(v))
			},
		})
	}
	Register(Toggle{
		Name: "tweaks.trim", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			state, err := unitProperty(h, "fstrim.timer", "ActiveState")
			return state == "active", err
		},
		Write: func(h *Host, on bool) error {
			return asking(h, "systemctl", map[bool]string{true: "enable", false: "disable"}[on], "--now", "fstrim.timer")
		},
	})
	Register(Toggle{
		Name: "tweaks.crash_reports", On: Every(5 * time.Second), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/crash-capture-off")), nil },
		Write: flipped("omarchy-toggle-crash-capture", "toggles/crash-capture-off"),
	})

	Register(Text{
		Name: "accounts.full_name", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			account, err := passwd(h)
			if err != nil {
				return "", err
			}
			name, _, _ := strings.Cut(account[4], ",")
			return name, nil
		},
		Check: func(name string) error {
			if err := oneLine(name); err != nil {
				return err
			}
			if strings.ContainsAny(name, ":,=") || len(name) > 100 {
				return errors.New("a name can have up to 100 characters, without colons, commas, or equals signs")
			}
			return nil
		},
		Write: func(h *Host, name string) error {
			account, err := passwd(h)
			if err != nil {
				return err
			}
			return h.Admin("usermod", "--comment", name, account[0])
		},
	})
	Register(Fact{Name: "accounts.user", Read: func(h *Host) (string, error) {
		account, err := passwd(h)
		if err != nil {
			return "", err
		}
		return account[0], nil
	}})
	Register(Text{
		Name: "accounts.groups", On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			groups, err := groups(h)
			return strings.Join(groups, ", "), err
		},
	})
	Register(Text{
		Name: "accounts.picture", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if file := h.Home(".face"); h.Exists(file) {
				return file, nil
			}
			return "", Absent("no picture")
		},
	})
	Offer(Action{Name: "accounts.set_picture", Takes: []Column{TextColumn("file")}, Changes: named(pictureGiven), Run: func(h *Host, a Args) (string, error) {
		return "", setPicture(h, a.Text("file"))
	}})
	Offer(Action{Name: "accounts.password", Run: func(h *Host, _ Args) (string, error) {
		// With an encrypted system drive this changes both, or the drive would keep the old one. Else it is passwd.
		return "Enter your new password in the terminal window that opens.", inTerminal(h, "omarchy-drive-password --login")
	}})
	Register(Toggle{
		Name: "security.passwordless_sudo", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			// It answers with its exit status, and prints when it ends. It asks sudo, which takes a while and
			// can only say something else after its rules have changed: also when time is up, a rule goes.
			return h.AgreesWhile(h.SignOf("/etc/sudoers", "/etc/sudoers.d"), "omarchy-sudo-passwordless", "--active"), nil
		},
	})
	Register(Toggle{
		Name: "security.passwordless_docker", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if !h.Has("docker") {
				return false, Absent("Docker is not installed")
			}
			groups, err := groups(h)
			return slices.Contains(groups, "docker"), err
		},
	})
	for name, command := range map[string]string{
		"security.allow_docker":         "omarchy-setup-security-sudoless-docker",
		"security.restrict_docker":      "omarchy-remove-security-sudoless-docker",
		"security.set_up_fingerprint":   "omarchy-setup-security-fingerprint",
		"security.set_up_key":           "omarchy-setup-security-fido2",
		"security.remove_fingerprint":   "omarchy-remove-security-fingerprint",
		"security.remove_key":           "omarchy-remove-security-fido2",
		"security.set_up_ssh":           "omarchy-setup-security-sshd",
		"security.passwordless_minutes": "omarchy-sudo-passwordless 15",
		// The first asks for how long. Told only its name again, it would turn it off, or ask anew if it is off by now.
		"security.allow_passwordless_start": "omarchy-setup-security-passwordless-login",
		"security.stop_passwordless_start":  "omarchy-setup-security-passwordless-login --disable",
	} {
		Offer(Action{Name: name, Run: func(h *Host, _ Args) (string, error) {
			return "Continue in the terminal window that opens.", inTerminal(h, command)
		}})
	}
	Register(Text{
		Name: "security.fingerprint", On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if _, err := h.Command("omarchy-hw-fingerprint"); err != nil {
				return "", Absent("no fingerprint reader")
			}
			return pamState(h, "pam_fprintd")
		},
	})
	Register(Text{
		Name: "security.key", On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (string, error) { return pamState(h, "pam_u2f") },
	})
}

// groups are those that the account is a member of. One that was just joined counts after the next restart.
func groups(h *Host) ([]string, error) {
	account, err := passwd(h)
	if err != nil {
		return nil, err
	}
	out, err := h.CommandOf("/etc/group", "id", "-Gn", account[0])
	return strings.Fields(out), err
}

// rename gives the machine another name. systemd asks for the password by itself.
func rename(h *Host, name string) error {
	was, err := trimmed(h, "/proc/sys/kernel/hostname")
	if err != nil {
		return err
	}
	if err := asking(h, "hostnamectl", "set-hostname", name); err != nil {
		return err
	}
	// A browser like Chrome marks its profile as in use with a link to "<machine>-<process>", and refuses to
	// open one that another machine uses. So they get the new name, as Omarchy does it.
	for _, depth := range []string{"*", "*/*"} {
		locks, _ := filepath.Glob(h.Path(h.Home(".config/" + depth + "/SingletonLock")))
		for _, lock := range locks {
			held, err := os.Readlink(lock)
			if err != nil {
				continue
			}
			process, ours := strings.CutPrefix(held, was+"-")
			if _, err := strconv.Atoi(process); !ours || err != nil {
				continue
			}
			// It is there all the time, or the browser would open the profile twice.
			next := lock + ".atmos"
			if os.Symlink(name+"-"+process, next) == nil && os.Rename(next, lock) != nil {
				_ = os.Remove(next)
			}
		}
	}
	return nil
}

// pamState is whether a way to prove who you are is set up for sudo.
func pamState(h *Host, module string) (string, error) {
	text, err := h.Text("/etc/pam.d/sudo")
	if strings.Contains(text, module) {
		return "Set up", err
	}
	return "Not set up", err
}

func trimmed(h *Host, path string) (string, error) {
	text, err := h.File(path)
	return strings.TrimSpace(string(text)), err
}

func firstNumber(h *Host, path string) (float64, error) {
	text, err := trimmed(h, path)
	if err != nil {
		return 0, err
	}
	first, _, _ := strings.Cut(text, " ")
	v, err := strconv.ParseFloat(first, 64)
	if err != nil {
		return 0, fmt.Errorf("%s holds %q", path, text)
	}
	return v, nil
}

// asking runs a command that has the desktop ask for the password by itself.
func asking(h *Host, name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args, Within: 3 * time.Minute})
	return allowed(err)
}

// allowed puts what systemd's commands say without the password in the words of all others. They say
// the same when the prompt was closed and when the password was wrong.
func allowed(err error) error {
	if err != nil {
		said := strings.TrimSuffix(err.Error(), ".")
		if strings.HasSuffix(said, "Access denied") || strings.HasSuffix(said, "nteractive authentication required") {
			return NotAllowed
		}
	}
	return err
}

// shown is one property of a command that prints name=value lines.
func shown(h *Host, property, name string, args ...string) (string, error) {
	out, err := h.Command(name, args...)
	if err != nil {
		return "", err
	}
	for l := range strings.Lines(out) {
		if k, v, _ := strings.Cut(strings.TrimSpace(l), "="); k == property {
			return v, nil
		}
	}
	return "", fmt.Errorf("%s doesn't report %s", name, property)
}

func unitProperty(h *Host, unit, property string) (string, error) {
	return shown(h, property, "systemctl", "show", unit, "-p", "LoadState,ActiveState,UnitFileState")
}

// kernelFile is named so that it is read after all others, of which many begin with 99: of two files
// with the same setting the later one counts. The one there was before came too early for that.
const (
	kernelFile  = "/etc/sysctl.d/zz-atmos.conf"
	kernelEarly = "/etc/sysctl.d/99-atmos.conf"
)

// setKernel changes a kernel setting now and for the next start.
func setKernel(h *Host, file, value string) error {
	return writeKernel(h, file, value, "sysctl -q -p "+kernelFile)
}

// unsetKernel leaves a kernel setting to the other files again. One of theirs may be for something
// that this machine doesn't have, which is not what was asked for.
func unsetKernel(h *Host, file string) error {
	return writeKernel(h, file, "", "{ sysctl -q --system || :; }")
}

// kernelText is what Atmos has set, from the early file until there is the other.
func kernelText(h *Host) (string, error) {
	text, err := h.Text(kernelFile)
	if err == nil && text == "" {
		return h.Text(kernelEarly)
	}
	return text, err
}

func writeKernel(h *Host, file, value, load string) error {
	text, err := kernelText(h)
	if err != nil {
		return err
	}
	// One command, so one password: write the file, then load it. The text goes in as input.
	_, err = h.Do(Do{
		Name: "sh", Args: []string{"-c", "cat > " + kernelFile + " && chmod 644 " + kernelFile + " && rm -f " + kernelEarly + " && " + load},
		Input: withKernelLine(text, strings.ReplaceAll(file, "/", "."), value), Admin: true,
	})
	return err
}

// withKernelLine is the text of the file with another value for a setting, or without it for "".
func withKernelLine(text, key, value string) string {
	lines := []string{"# Written by Atmos."}
	for l := range strings.Lines(text) {
		if name, _, ok := strings.Cut(l, "="); ok && strings.TrimSpace(name) != key {
			lines = append(lines, strings.TrimSpace(l))
		}
	}
	if value != "" {
		lines = append(lines, key+" = "+value)
	}
	return strings.Join(lines, "\n") + "\n"
}

// passwd is the user's line in the account list.
func passwd(h *Host) ([]string, error) {
	id := strconv.Itoa(os.Getuid())
	if h.Pretending() {
		id = "1000"
	}
	return accountOf(h, id)
}

// accountOf returns the fields of an account in /etc/passwd.
func accountOf(h *Host, id string) ([]string, error) {
	text, err := h.File("/etc/passwd")
	if err != nil {
		return nil, err
	}
	for l := range strings.Lines(string(text)) {
		if f := strings.Split(strings.TrimSpace(l), ":"); len(f) == 7 && f[2] == id {
			return f, nil
		}
	}
	if u, err := user.Current(); err == nil && u.Uid == id && !h.Pretending() { // kept elsewhere
		return []string{u.Username, "", u.Uid, u.Gid, u.Name, u.HomeDir, ""}, nil
	}
	return nil, errors.New("/etc/passwd does not list this user")
}

var errNoPicture = errors.New("choose a PNG, JPEG, or WebP picture")

func setPicture(h *Host, file string) error {
	file, err := chosen(h, file)
	if err != nil {
		return err
	}
	info, err := os.Stat(h.Path(file))
	if err != nil {
		return err
	}
	if !info.Mode().IsRegular() {
		return errNoPicture
	}
	if info.Size() > protocol.PictureLimit {
		return errors.New("choose a picture of up to 5 MB")
	}
	data, err := os.ReadFile(h.Path(file))
	if err != nil {
		return err
	}
	if !isPicture(data) {
		return errNoPicture
	}
	for _, name := range []string{".face", ".face.icon"} {
		if err := h.Edit(h.Home(name), func(string) (string, error) { return string(data), nil }); err != nil {
			return err
		}
	}
	return nil
}

const (
	userUnits = ".config/systemd/user/"
	reminder  = "atmos-updates"
)

// It looks where Atmos does, as only one can look at a time where Omarchy's bar looks, and takes turns with it.
// There may be no network yet, so it tries for an hour.
const reminderService = `# Written by Atmos.
[Unit]
Description=Tell when updates are ready

[Service]
Type=oneshot
ExecStart=/bin/sh -c '\
  export CHECKUPDATES_DB="%h/.cache/atmos/updates"; \
  mkdir -p "$$CHECKUPDATES_DB"; \
  for try in 1 2 3 4 5 6 7 8 9 10 11 12; do \
    found=$$(flock -o "$$CHECKUPDATES_DB" checkupdates --nocolor); \
    [ $$? -eq 1 ] || break; \
    sleep 300; \
  done; \
  n=$$(echo "$$found" | grep -c .); \
  case $$n in 0) exit 0 ;; 1) what="1 package" ;; *) what="$$n packages" ;; esac; \
  notify-send --app-name=Atmos "Updates are ready" "$$what can be updated. Open Atmos or run omarchy update."'
`

const reminderTimer = `# Written by Atmos.
[Unit]
Description=Look for updates every day

[Timer]
OnCalendar=daily
Persistent=true
RandomizedDelaySec=1h

[Install]
WantedBy=timers.target
`

func remindOfUpdates(h *Host, on bool) error {
	unit := reminder + ".timer"
	if !on {
		if err := h.Run("systemctl", "--user", "disable", "--now", unit); err != nil {
			return err
		}
	}
	for file, text := range map[string]string{unit: reminderTimer, reminder + ".service": reminderService} {
		if !on {
			text = ""
		}
		if err := h.Edit(h.Home(userUnits+file), func(string) (string, error) { return text, nil }); err != nil {
			return err
		}
	}
	if err := h.Run("systemctl", "--user", "daemon-reload"); err != nil || !on {
		return err
	}
	return h.Run("systemctl", "--user", "enable", "--now", unit)
}

func language(h *Host) (string, error) {
	sign := h.SignOf(formatFiles[0], h.Home(".config/omarchy/language"))
	out, err := h.CommandWhile(sign, "omarchy-language")
	return strings.TrimSpace(out), err
}

// formats are the ways to write dates and numbers, each with an example. Those of a language go by its English
// name, as they do in the list of languages.
func formats(h *Host) ([]Option, error) {
	var known map[string]struct{ EnglishName, Locale string }
	var examples map[string]string
	// Without these files there are still the names that the command gives.
	for i, into := range map[int]any{0: &known, 2: &examples} {
		if data, err := h.File(formatFiles[i]); err == nil {
			if err := json.Unmarshal(data, into); err != nil {
				return nil, fmt.Errorf("%s: %w", formatFiles[i], err)
			}
		}
	}
	same := opt("default", "Same as the language")
	if now, err := language(h); err == nil {
		same.About = examples[known[now].Locale]
	}
	options := []Option{same}
	places := countries(h)
	out, err := h.CommandWhile(h.SignOf(formatFiles...), "omarchy-region-formats", "list")
	for l := range strings.Lines(out) {
		f := strings.Split(strings.TrimSpace(l), "\t")
		if len(f) < 2 {
			continue
		}
		option := opt(f[0], f[1])
		if name := known[f[0]].EnglishName; name != "" {
			option.Label, option.Also = name, f[1]
		}
		if len(f) > 2 {
			option.About = f[2]
		}
		// A region is called by its locale, such as "en-US".
		country := countryOf(cmp.Or(known[f[0]].Locale, strings.ReplaceAll(f[0], "-", "_")))
		option.Also = foundBy(option.Also, places[country], countryAlso[country])
		options = append(options, option)
	}
	return options, err
}

// ownNames is what languages call themselves, by their English names: "Dansk" for Danish.
func ownNames(h *Host) map[string]string {
	var known map[string]struct{ Name, EnglishName string }
	own := map[string]string{}
	if data, err := h.File(formatFiles[0]); err == nil && json.Unmarshal(data, &known) == nil {
		// Always the same one of the two for Chinese.
		for _, code := range slices.Sorted(maps.Keys(known)) {
			l := known[code]
			own[withoutAside(l.EnglishName)] = withoutAside(l.Name)
		}
	}
	return own
}

// withoutAside is a name without what follows it in brackets.
func withoutAside(name string) string {
	name, _, _ = strings.Cut(name, " (")
	return name
}

// languages are those that Omarchy speaks, by their English names.
func languages(h *Host) ([]Option, error) {
	var known map[string]struct{ Locale string }
	if data, err := h.File(formatFiles[0]); err == nil {
		// It is only for the countries, which a search can do without.
		_ = json.Unmarshal(data, &known)
	}
	places := countries(h)
	out, err := h.CommandWhile(h.SignOf(formatFiles[0]), "omarchy-language", "list")
	var options []Option
	for l := range strings.Lines(out) {
		f := strings.Split(strings.TrimSpace(l), "\t")
		if len(f) < 3 {
			continue
		}
		country := countryOf(known[f[1]].Locale)
		// Not every script can be drawn in the window, so its own name is only there to be searched for.
		options = append(options, Option{Value: f[1], Label: f[2], Also: foundBy(f[0], places[country], countryAlso[country])})
	}
	return options, err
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
