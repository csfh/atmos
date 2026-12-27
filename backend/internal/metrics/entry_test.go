package metrics

import (
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAShellTakesItForOneWord(t *testing.T) {
	for text, want := range map[string]string{"org.x.Paint.desktop": "org.x.Paint.desktop", "my app": "'my app'", "it's": `'it'\''s'`, "$(x)": "'$(x)'"} {
		if got := shellWord(text); got != want {
			t.Errorf("%q becomes %q", text, got)
		}
	}
}

// An entry is read in more forms than most are written in, and in each of them it can be switched.
func TestAnEntryIsSwitchedAsItIsRead(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	hidden := func(text string) bool {
		t.Helper()
		if err := h.Edit("/a.desktop", func(string) (string, error) { return text, nil }); err != nil {
			t.Fatal(err)
		}
		e, err := readEntry(h.Fresh(), "/a.desktop")
		if err != nil || e["Exec"] != "paint" {
			t.Errorf("%q: %v, %v", text, e, err)
		}
		return e.yes("Hidden")
	}
	for _, text := range []string{
		"[Desktop Entry]\nExec=paint\n",
		"# mine\n [Desktop Entry] \nExec = paint\n Hidden = false\n",
		"[Desktop Entry]\r\nHidden=true\r\nExec=paint\r\n[Desktop Action new]\r\nExec=paint -n\r\n",
	} {
		if off := idleEntry(text, false); !hidden(off) {
			t.Errorf("%q is still on: %q", text, off)
		}
		if on, err := startingEntry(h, "a", text, false); err != nil || hidden(on) {
			t.Errorf("%q is still off: %q, %v", text, on, err)
		}
	}
}
