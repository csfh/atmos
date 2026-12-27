package metrics

import (
	"bytes"
	"os"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// The former picture comes back as it was, also one that couldn't be chosen today.
func TestAFormerPictureIsKeptWhateverItIs(t *testing.T) {
	root := t.TempDir()
	host := func() *metric.Host { return metric.NewHost(root, time.Now()) }
	face, other := root+host().Home(accountPicture), host().Home("other.png")
	if err := os.MkdirAll(root+host().Home(""), 0o755); err != nil {
		t.Fatal(err)
	}
	large := bytes.Repeat([]byte("large"), protocol.PictureLimit/4)
	picture := []byte("\x89PNG\r\n\x1a\n and the rest")
	for file, holds := range map[string][]byte{face: large, root + other: picture} {
		if err := os.WriteFile(file, holds, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	is := func(want []byte) {
		t.Helper()
		if now, err := os.ReadFile(face); err != nil || !bytes.Equal(now, want) {
			t.Errorf("%d bytes instead of %d: %v", len(now), len(want), err)
		}
	}
	former, _, err := formerPicture(host())
	if err != nil {
		t.Fatal(err)
	}
	if err := setPicture(host(), other); err != nil {
		t.Fatal(err)
	}
	is(picture)
	if err := setPicture(host(), former); err != nil {
		t.Fatal(err)
	}
	is(large)
}
