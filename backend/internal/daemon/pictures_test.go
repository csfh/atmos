package daemon

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/csfh/atmos/backend/internal/protocol"
)

func TestPicturesAreSentOnce(t *testing.T) {
	dir := t.TempDir()
	write := func(name string, size int) string {
		file := filepath.Join(dir, name)
		if err := os.WriteFile(file, bytes.Repeat([]byte{7}, size), 0o600); err != nil {
			t.Fatal(err)
		}
		return file
	}
	face, large, none := write("face", 3), write("large", protocol.PictureLimit+1), filepath.Join(dir, "none")
	socket, _, _ := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	c.next(t) // hello
	get := func(known map[string]string) map[string]any {
		body, _ := json.Marshal(map[string]any{"id": 1, "op": "pictures.get", "value": known})
		return c.reply(t, string(body))["result"].(map[string]any)["pictures"].(map[string]any)
	}
	found := get(map[string]string{face: "", large: "", none: "", dir: "", "face": ""})
	first := found[face].(map[string]any)
	if !bytes.Equal(first["data"].([]byte), []byte{7, 7, 7}) || first["version"] == "" {
		t.Errorf("%v", first)
	}
	for _, file := range []string{large, none, dir, "face"} {
		if one, answered := found[file].(map[string]any); !answered || len(one) != 0 {
			t.Errorf("%s: %v", file, found[file])
		}
	}
	version := first["version"].(string)
	if again := get(map[string]string{face: version})[face].(map[string]any); again["data"] != nil || again["version"] != version {
		t.Errorf("sent again: %v", again)
	}
	write("face", 4)
	if other := get(map[string]string{face: version})[face].(map[string]any); len(other["data"].([]byte)) != 4 {
		t.Errorf("still the old one: %v", other)
	}
}

func TestPicturesFitInAMessage(t *testing.T) {
	dir, known := t.TempDir(), map[string]any{}
	for _, name := range []string{"a", "b", "c", "d", "e"} {
		file := filepath.Join(dir, name)
		if err := os.WriteFile(file, make([]byte, protocol.PictureLimit), 0o600); err != nil {
			t.Fatal(err)
		}
		known[file] = ""
	}
	for rounds := 0; len(known) > 0; rounds++ {
		found := pictures("", known)
		if len(found) == 0 || len(found) > 2 || rounds > 2 {
			t.Fatalf("%d in one answer", len(found))
		}
		for file := range found {
			delete(known, file)
		}
	}
}
