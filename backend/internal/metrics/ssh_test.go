package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestHowToSignInOverSSH(t *testing.T) {
	const main = "/etc/ssh/sshd_config"
	const own = "/etc/ssh/sshd_config.d/10-own.conf"
	const keys = "/home/user/.ssh/authorized_keys"
	const hardened = "PasswordAuthentication no\nKbdInteractiveAuthentication no\n"
	const arch = "Include /etc/ssh/sshd_config.d/*.conf\nAuthorizedKeysFile\t.ssh/authorized_keys\n"
	const pam = "/etc/ssh/sshd_config.d/99-archlinux.conf"
	for name, c := range map[string]struct {
		files map[string]string
		want  string
	}{
		"nothing said":             {nil, "Password or key"},
		"as it is installed":       {map[string]string{main: arch, pam: "KbdInteractiveAuthentication no\nUsePAM yes\n"}, "Password or key"},
		"set up":                   {map[string]string{main: arch, own: hardened, keys: "# mine\nssh-ed25519 AAAA a\n\n"}, "Key only · 1 key added"},
		"several keys":             {map[string]string{main: arch, own: hardened, keys: "ssh-ed25519 AAAA a\nssh-rsa AAAA b\n"}, "Key only · 2 keys added"},
		"nobody can":               {map[string]string{main: arch, own: hardened}, "Key only · no key added"},
		"the first counts":         {map[string]string{main: "passwordauthentication=yes\n" + arch, own: hardened}, "Password or key"},
		"not that included":        {map[string]string{main: arch, own + ".off": hardened}, "Password or key"},
		"nor one that is a note":   {map[string]string{main: "#PasswordAuthentication no\n"}, "Password or key"},
		"PAM asks for it, too":     {map[string]string{main: "PasswordAuthentication no\nUsePAM yes\n"}, "Password or key"},
		"only with PAM":            {map[string]string{main: "PasswordAuthentication \"no\" # never\n"}, "Key only · no key added"},
		"no keys":                  {map[string]string{main: "PubkeyAuthentication no\n"}, "Password only"},
		"keys are elsewhere":       {map[string]string{main: "AuthorizedKeysFile /etc/ssh/keys/%u\n" + hardened}, "Key only"},
		"some may":                 {map[string]string{main: hardened + "Match Address 192.0.2.0/24\n  PasswordAuthentication yes\n"}, "Set in sshd_config"},
		"some, for something else": {map[string]string{main: hardened + "Match User guest\n  X11Forwarding no\n"}, "Key only · no key added"},
		"it takes both":            {map[string]string{main: "AuthenticationMethods publickey,password\n"}, "Set in sshd_config"},
		"one that includes itself": {map[string]string{main: "Include sshd_config\nPasswordAuthentication no\n"}, "Key only · no key added"},
	} {
		root := machine(t, "before")
		for _, own := range []string{"etc/ssh", "home/user/.ssh"} {
			if err := os.RemoveAll(filepath.Join(root, own)); err != nil {
				t.Fatal(err)
			}
		}
		for file, text := range c.files {
			path := filepath.Join(root, file)
			if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if got, err := sshSignIn(metric.NewHost(root, time.Now())); err != nil || got != c.want {
			t.Errorf("%s: %q, not %q (%v)", name, got, c.want, err)
		}
	}
}

// What to run elsewhere is told only while it works, and with the port, if that isn't the usual one.
func TestTheCommandToSignInFromElsewhere(t *testing.T) {
	root := machine(t, "before")
	commands := filepath.Join(root, "commands")
	change := func(file, old, now string) {
		t.Helper()
		path := filepath.Join(commands, file)
		text, err := os.ReadFile(path)
		if err != nil || !strings.Contains(string(text), old) {
			t.Fatalf("%s has no %q: %v", file, old, err)
		}
		if err := os.WriteFile(path, []byte(strings.ReplaceAll(string(text), old, now)), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	is := func(want string) {
		t.Helper()
		got, err := sshCommand(metric.NewHost(root, time.Now()))
		if err != nil {
			got = err.Error()
		}
		if got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
	is("ssh user@192.0.2.7")
	change("ss -H -tulnp --cgroup", ":22 ", ":2222 ")
	is("ssh -p 2222 user@192.0.2.7")
	unit := "systemctl show sshd.service -p LoadState,ActiveState,UnitFileState"
	change(unit, "ActiveState=active", "ActiveState=inactive")
	is("SSH server is off")
	change(unit, "LoadState=loaded", "LoadState=not-found")
	is("OpenSSH is not installed")
}
