package metrics

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A VPN that needs something typed asks for it in a terminal window, and one that fails says why. The programs are
// made up, and there are no others.
func TestSwitchingAVPN(t *testing.T) {
	const goesOn = "Continue in the terminal window that opens."
	const terminal = "systemd-run --user --quiet --collect --property=ExitType=cgroup -- omarchy-launch-floating-terminal-with-presentation "
	for _, c := range []struct {
		id            string
		on            bool
		fails, state  string
		want, problem string
		last          string
	}{
		{"0a-1", true, "", "", "", "", "nmcli connection up uuid 0a-1"},
		{"0a-1", true, "Error: Connection activation failed: Secrets were required, but not provided", "", goesOn, "", terminal + "nmcli --ask connection up uuid 0a-1"},
		{"0a-1", true, "Error: Connection activation failed: No valid secrets", "", goesOn, "", terminal + "nmcli --ask connection up uuid 0a-1"},
		{"0a; reboot", true, "Error: No valid secrets", "", "", "No valid secrets", "nmcli connection up uuid 0a; reboot"},
		{"0a-1", true, "Error: Connection activation failed: The VPN service 'org.freedesktop.NetworkManager.openvpn' was not installed.", "", "", "the NetworkManager plugin for this kind of VPN is not installed", ""},
		{"0a-1", true, "Error: Connection activation failed: The base network connection was interrupted", "", "", "a VPN needs a network connection. Connect to a network first", ""},
		{"0a-1", true, "Error: Connection activation failed: The connection attempt timed out", "", "", "the VPN server didn't respond", ""},
		{"0a-1", true, "Error: Connection activation failed: The VPN service stopped unexpectedly", "", "", "the VPN program stopped. Its settings may be wrong", ""},
		{"0a-1", false, "Error: '0a-1' is not an active connection.\nError: no active connection provided.", "", "", "", "nmcli connection down uuid 0a-1"},
		{"tailscale", true, "", "Stopped", "", "", "tailscale up"},
		{"tailscale", true, "", "NeedsLogin", goesOn, "", terminal + "sudo tailscale up"},
		{"tailscale", false, "", "NeedsLogin", "", "", "tailscale down"},
		{"tailscale", true, "", "NeedsMachineAuth", "", "this machine has to be approved first, in the admin console of Tailscale", ""},
		{"tailscale", true, "", "off", "", "", "systemctl start tailscaled.service; tailscale up"},
		{"tailscale", true, "Access denied: checkprefs access denied\n\nUse 'sudo tailscale up'.\nTo not require root, use 'sudo tailscale set --operator=$USER' once.", "Stopped", "", "", "pkexec DIR/tailscale up"},
	} {
		dir := t.TempDir()
		restore := metric.OnlyPrograms(dir)
		put := func(name, script string) {
			t.Helper()
			log := "#!/bin/sh\n[ \"$1\" = status ] || [ \"$1\" = show ] || echo \"" + name + " $*\" >> " + dir + "/did\n"
			if err := os.WriteFile(filepath.Join(dir, name), []byte(log+script), 0o755); err != nil {
				t.Fatal(err)
			}
		}
		fail := ""
		if c.fails != "" {
			fail = "printf '%s\\n' \"" + strings.ReplaceAll(c.fails, "$", "\\$") + "\" >&2\nexit 1\n"
		}
		put("nmcli", fail)
		answers := "echo '{\"BackendState\":\"" + c.state + "\"}'"
		if c.state == "off" {
			answers = "[ -e " + dir + "/up ] && echo '{\"BackendState\":\"Stopped\"}'"
		}
		put("tailscale", `if [ "$1" = status ]; then `+answers+"; exit; fi\n"+fail)
		put("systemctl", `if [ "$1" = show ]; then echo ActiveState=inactive; exit; fi`+"\n: > "+dir+"/up\n")
		put("pkexec", "")
		put("systemd-run", "")
		said, err := switchVPN(metric.NewHost("", time.Now()), metric.Args{"id": c.id, "on": c.on})
		restore()
		problem := ""
		if err != nil {
			problem = err.Error()
		}
		if said != c.want || problem != c.problem {
			t.Errorf("%s %v, %q: said %q, %q", c.id, c.on, c.fails, said, problem)
		}
		did, _ := os.ReadFile(filepath.Join(dir, "did"))
		all := strings.Split(strings.TrimSpace(strings.ReplaceAll(string(did), dir, "DIR")), "\n")
		last := all[len(all)-1]
		if c.state == "off" {
			last = strings.Join(all, "; ")
		}
		if c.last != "" && last != c.last {
			t.Errorf("%s %v, %q: ran %q", c.id, c.on, c.fails, last)
		}
	}
}

// Tailscale is listed also while it can't be connected, and says why.
func TestTailscaleSaysWhatItNeeds(t *testing.T) {
	const asked = "commands/tailscale status --json --peers=false"
	for _, c := range []struct {
		answer, unit string
		installed    bool
		listed       bool
		needs        any
	}{
		{`{"BackendState":"Stopped"}`, "", true, true, nil},
		{`{"BackendState":"NeedsLogin"}`, "", true, true, "Not signed in"},
		{`{"BackendState":"NeedsMachineAuth"}`, "", true, true, "Not approved yet"},
		{"", "ActiveState=inactive\n", true, true, "Not running"},
		{"", "ActiveState=active\n", true, true, nil},
		{"", "", false, false, nil},
	} {
		root := machine(t, "before")
		if err := os.Remove(filepath.Join(root, asked)); err != nil {
			t.Fatal(err)
		}
		put := func(file, text string) {
			t.Helper()
			if err := os.WriteFile(filepath.Join(root, file), []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if c.answer != "" {
			put(asked, c.answer)
		}
		if c.unit != "" {
			put("commands/systemctl show tailscaled.service -p LoadState,ActiveState,UnitFileState", c.unit)
		}
		if c.installed {
			put("usr/bin/tailscale", "")
		}
		rows, err := vpns(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		i := slices.IndexFunc(rows, func(r metric.Row) bool { return r["id"] == "tailscale" })
		if (i >= 0) != c.listed || c.listed && rows[i]["needs"] != c.needs {
			t.Errorf("%+v: %v", c, rows)
		}
	}
}
