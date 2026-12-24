package metrics

import "testing"

func TestAValueThatMayBeASecretIsKnown(t *testing.T) {
	for _, l := range [][2]string{
		{"GITHUB_TOKEN", "x"}, {"OPENAI_API_KEY", "x"}, {"AWS_ACCESS_KEY_ID", "x"}, {"AWS_SECRET_ACCESS_KEY", "x"},
		{"PGPASSWORD", "x"}, {"RESTIC_PASS", "x"}, {"STRIPE_KEY", "x"}, {"GH_PAT", "x"}, {"npm_auth", "x"},
		{"DATABASE_URL", "postgres://me:hunter2@db.example/app"}, {"HTTPS_PROXY", "http://me:hunter2@proxy:3128"},
	} {
		if !isSecret(l[0], l[1]) {
			t.Errorf("%s=%s would be shown", l[0], l[1])
		}
	}
	for _, l := range [][2]string{
		{"EDITOR", "nvim"}, {"PATH", "/usr/bin:/bin"}, {"OLDPWD", "/home/user"}, {"PWD", "/home/user"},
		{"SSH_AUTH_SOCK", "/run/user/1000/ssh"}, {"KEYBOARD_LAYOUT", "us"}, {"XDG_SESSION_PATH", "/org/a"},
		{"HTTPS_PROXY", "http://proxy:3128"}, {"HOMEPAGE", "https://example.com/a:b"}, {"GIT_REMOTE", "ssh://git@example.com/a"},
		// Nothing isn't hidden.
		{"GITHUB_TOKEN", ""},
	} {
		if isSecret(l[0], l[1]) {
			t.Errorf("%s=%s would be hidden", l[0], l[1])
		}
	}
}
