package entering

import "testing"

func TestACombinationIsWrittenAsInTheList(t *testing.T) {
	for query, written := range map[string]string{
		"super+f7":       "Super + F7",
		"shift win home": "Super + Shift + Home",
		"ctrl-alt-del":   "Ctrl + Alt + Delete",
		"alt ,":          "Alt + ,",
		"super":          "",
		"super shift":    "",
		"super a b":      "",
		"control sound":  "",
		"window":         "",
	} {
		got, ok := Combination(query)
		if got != written || ok != (written != "") {
			t.Errorf("Combination(%q) = %q, %v; want %q", query, got, ok, written)
		}
	}
	for query, only := range map[string]bool{
		"ctrl s": true, "Control+S": true, "control s": false, "windows l": false, "win l": true,
	} {
		if _, ok := OnlyKeys(query); ok != only {
			t.Errorf("OnlyKeys(%q) is %v, not %v", query, ok, only)
		}
	}
}
