package metrics

import (
	"os"
	"path/filepath"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestScreensGoBackToWhatTheyWere(t *testing.T) {
	root := t.TempDir()
	put := func(path, text string) {
		t.Helper()
		full := filepath.Join(root, path)
		_ = os.MkdirAll(filepath.Dir(full), 0o755)
		if err := os.WriteFile(full, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	put("hyprland.json", `{"monitors all": [{"name": "DP-1"}, {"name": "DP-2"}, {"name": "HDMI-A-1"}]}`)
	const ask = "commands/omarchy-brightness-display --monitor "
	put(ask+"DP-1", "80\n")
	put(ask+"DP-2", "5\n") // darker than that already; the third doesn't say
	h := metric.NewHost(root, time.Now())
	d := &desk{h: h}
	d.darken()
	if text, _ := h.Fresh().Text(h.Home(dimmedFile)); text != `{"DP-1":{"Was":80,"To":10}}`+"\n" {
		t.Errorf("remembered %q", text)
	}

	// Cut off here, and started anew with the screen still dark.
	put(ask+"DP-1", "10\n")
	d = &desk{h: h.Fresh()}
	go func() {
		for range 200 { // the screen follows
			if slices.Contains(h.Did(), "omarchy-brightness-display --no-osd --monitor DP-1 80%") {
				_ = os.WriteFile(filepath.Join(root, ask+"DP-1"), []byte("80\n"), 0o644)
				return
			}
			time.Sleep(5 * time.Millisecond)
		}
	}()
	d.recover()
	want := []string{"omarchy-brightness-display --no-osd --monitor DP-1 10%", "omarchy-brightness-display --no-osd --monitor DP-1 80%"}
	if did := slices.Compact(h.Did()); !slices.Equal(did, want) {
		t.Errorf("did %q", did)
	}
	if h.Exists(h.Home(dimmedFile)) {
		t.Error("the note was left behind")
	}
}
