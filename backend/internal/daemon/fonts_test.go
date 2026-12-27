package daemon

import (
	"bytes"
	"os"
	"path/filepath"
	"testing"
)

// The font for code is the one that fontconfig has for it, which is where Omarchy sets it.
func TestAWindowIsHandedTheFontForCode(t *testing.T) {
	root := t.TempDir()
	write := func(path string, data []byte) {
		path = filepath.Join(root, path)
		if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, data, 0o600); err != nil {
			t.Fatal(err)
		}
	}
	const match = "commands/fc-match --format=%{family[0]}|%{file} monospace"
	socket, _, _ := start(t, &Daemon{Root: root}, 0)
	c := dial(t, socket)
	c.next(t) // hello
	ask := func() map[string]any { return c.reply(t, `{"id": 1, "op": "fonts.code"}`) }

	if answer := ask(); answer["ok"] == true {
		t.Errorf("there is none, but it says %v", answer)
	}
	write(match, []byte("Some Mono|/fonts/some.ttf\n"))
	if answer := ask(); answer["ok"] == true {
		t.Errorf("its file is missing, but it says %v", answer)
	}
	write("fonts/some.ttf", []byte{0, 1, 0, 0})
	found, _ := ask()["result"].(map[string]any)
	if data, _ := found["data"].([]byte); found["family"] != "Some Mono" || !bytes.Equal(data, []byte{0, 1, 0, 0}) {
		t.Errorf("it hands over %v", found)
	}
	write("fonts/some.ttf", make([]byte, fontLimit+1))
	if answer := ask(); answer["ok"] == true {
		t.Error("it is too large for a message, but it was sent")
	}
}
