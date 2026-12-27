package entering

import "testing"

// Keys that a search asks for are found by the shortcuts that have them, and a shortcut that only begins like them is less
// of a match.
func TestAShortcutIsFoundByItsKeys(t *testing.T) {
	for _, c := range []struct {
		query, shortcut string
		rank            int
		ok              bool
	}{
		{"super f", "Super + F", 0, true},
		{"super+f", "Super + F", 0, true},
		{"super + f", "Super + F", 0, true},
		{"win-f", "Super + F", 0, true},
		{"f super", "Super + F", 0, true},
		{"meta f", "Super + F", 0, true},
		{"super f", "Super + Ctrl + F", 1, true},
		{"super a", "Super + F", 0, false},
		{"super return", "Super + Enter", 0, true},
		{"super comma", "Super + ,", 0, true},
		{"super minus", "Super + -", 0, true},
		{"super+-", "Super + -", 0, true},
		{"super arrow", "Super + Left", 0, true},
		{"super left", "Super + Left", 0, true},
		{"super left click", "Super + Left button", 0, true},
		{"alt volume up", "Alt + Volume up", 0, true},
		{"super shift s", "Super + F", 0, false},
	} {
		chord, ok := ChordOf(c.query)
		if !ok {
			t.Errorf("%q is not a chord", c.query)
			continue
		}
		rank, found := chord.Rank(c.shortcut)
		if found != c.ok || found && rank != c.rank {
			t.Errorf("%q against %q gave %d, %v", c.query, c.shortcut, rank, found)
		}
	}
	if _, ok := ChordOf("control"); ok {
		t.Errorf("control alone is a chord")
	}
	if key, ok := SingleKey("escape"); !ok || len(key) != 1 {
		t.Errorf("escape is %v, %v", key, ok)
	}
	if rank, ok := mustChord(t, "escape").Rank("Esc"); !ok || rank != 0 {
		t.Errorf("escape against Esc gave %d, %v", rank, ok)
	}
}

func mustChord(t *testing.T, query string) Chord {
	t.Helper()
	key, ok := SingleKey(query)
	if !ok {
		t.Fatalf("%q is not one key", query)
	}
	return key
}

// Keys that are only keys are free when nothing has them; a word may be one of the keys.
func TestOnlyKeysAreSure(t *testing.T) {
	for query, sure := range map[string]bool{
		"super shift s":  true,
		"super shift f7": true,
		"super":          true,
		"control sound":  false,
		"super copy":     false,
	} {
		chord, _ := ChordOf(query)
		if got := chord.IsSure(); got != sure {
			t.Errorf("%q is sure %v, not %v", query, got, sure)
		}
	}
}
