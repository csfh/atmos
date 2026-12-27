package metric

import (
	"os"
	"testing"
	"time"
)

// The session can have more folders with programs than atmosd was started with.
func TestAProgramIsFoundAsInTheSession(t *testing.T) {
	dir := t.TempDir()
	if err := os.WriteFile(dir+"/only-here", []byte("#!/bin/sh\necho found\n"), 0o755); err != nil {
		t.Fatal(err)
	}
	defer OnlyPrograms(dir)()
	h := NewHost("", time.Now())
	if said, err := h.Do(Do{Name: "only-here"}); said != "found\n" || err != nil || !h.Has("only-here") {
		t.Errorf("%q %v", said, err)
	}
	if _, err := h.Do(Do{Name: "nowhere-at-all"}); Code(err) != "unavailable" || h.Has("nowhere-at-all") {
		t.Errorf("%v", err)
	}
}
