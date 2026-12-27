package metric

import (
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestAFileIsReadOncePerRound(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "f")
	write := func(s string) {
		if err := os.WriteFile(path, []byte(s), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	write("1")
	h := NewHost(dir, time.Now())
	first, _ := h.File("/f")
	write("2")
	again, _ := h.File("/f")
	next, _ := NewHost(dir, time.Now()).File("/f")
	if string(first)+string(again)+string(next) != "112" {
		t.Fatalf("got %s %s %s", first, again, next)
	}
}

// A dialog for another folder starts from one that is there.
func TestAFolderThatIsGoneHasANearestOne(t *testing.T) {
	root := t.TempDir()
	if err := os.MkdirAll(root+"/data/film", 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(root+"/data/a file", nil, 0o644); err != nil {
		t.Fatal(err)
	}
	for folder, want := range map[string]string{
		"/data/film": "/data/film", "/data/film/a/b": "/data/film", "/data/a file": "/data", "/elsewhere/shots": "/", "": "", "shots": "shots",
	} {
		if got := NewHost(root, time.Now()).Nearest(folder); got != want {
			t.Errorf("%q: %q, not %q", folder, got, want)
		}
	}
}
