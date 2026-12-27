package search

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/view"
)

func TestATextSaysAWord(t *testing.T) {
	for _, c := range []struct {
		text, word string
		want       bool
	}{
		{"Night light", "LIGHT", true},
		{"Bluetooth", "tooth", true},
		{"Bluetooth", "to", false},
		{"Displays", "s", false},
		{"Settings of sound", "s", true},
		{"Processor", "cpu", false},
		{"Größe", "öß", true},
		{"1.2-1 · 23 KB", "1.2-1", true},
		{"Wi-Fi", "wi-fi", true},
		{"Wi-Fi", "wifi", true},
		{"Known Wi-Fi", "wif", true},
		{"Audio Mute", "audiomute", true},
		{"Größe 2", "größe2", true},
		{"package-177", "age", true},
	} {
		if got := says(c.text, c.word, 3); got != c.want {
			t.Errorf("%s says %s: %v", c.text, c.word, got)
		}
	}
}

func TestWhatOnlyAsksIsNotMarked(t *testing.T) {
	for _, c := range []struct{ query, want string }{
		{"how do i change my wallpaper", "change wallpaper"},
		{"Where is the clock?", "clock"},
		{"?", "?"},
		{"night light", "night light"},
		{"do", "do"},
		{"how do i", "how do i"},
		{"", ""},
	} {
		if got := telling(c.query); got != c.want {
			t.Errorf("telling(%q) is %q, want %q", c.query, got, c.want)
		}
	}
	// Nor is a result explained by it.
	if got := toldBy("bar", "where is the clock?"); got == nil || got.Part != "Its clock" {
		t.Errorf("told by the bar is %v, want its clock", got)
	}
}

func TestATypoIsOneSlip(t *testing.T) {
	for _, c := range []struct{ asked, word string }{
		{"voluem", "volume"},
		{"blutooth", "bluetooth"},
		{"volumme", "volume"},
		{"vomume", "volume"},
		{"brigt", "brightness"},
	} {
		if !mistyped(c.asked, c.word) {
			t.Errorf("%s is not taken for %s", c.asked, c.word)
		}
	}
	for _, c := range []struct{ asked, word string }{
		{"vlouem", "volume"},
		{"volt", "volume"},
		{"printer", "pointer"},
		{"volumes on", "volume"},
		{"window", "wide"},
	} {
		if mistyped(c.asked, c.word) {
			t.Errorf("%s is taken for %s", c.asked, c.word)
		}
	}
}

func TestAnAddressIsNotFoundByWordsThatItDoesNotHave(t *testing.T) {
	words := tokens("com.mitchellh.ghostty")
	for _, want := range []string{"com", "mitchellh", "ghostty", "mitchellhghostty"} {
		if !slices.Contains(words, want) {
			t.Errorf("%s is not a word of it: %v", want, words)
		}
	}
	for _, word := range words {
		if len(word) >= len("commit") && word[:len("commit")] == "commit" {
			t.Errorf("commit is a word of it: %v", words)
		}
	}
}

func TestASlipInANameIsUnderstoodAnywhereInIt(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"pssword", "accounts", "Password"},
		{"buletooth", "bluetooth", "Bluetooth"},
		{"kayboard", "input", "Keyboard layout"},
		{"vlume", "sound", "Volume"},
		{"tehme", "appearance", "Theme"},
		{"powr", "power", "Power"},
		{"sond", "sound", "Sound"},
		{"wfi", "network", "Wi-Fi"},
	} {
		found := lookFor(c.query)
		ok := false
		for _, f := range found[:min(4, len(found))] {
			ok = ok || f.page == c.page && f.label == c.label
		}
		if !ok {
			t.Errorf("%s: %v", c.query, found)
		}
	}
	// What isn't here isn't taken for something else.
	for _, query := range []string{"printer", "hotspot", "gps", "lid", "ping", "mail"} {
		if found := lookFor(query); len(found) != 0 {
			t.Errorf("%s: %v", query, found)
		}
	}
}

func TestAListFindsWhatIsNearlyCalledThat(t *testing.T) {
	rows := []view.Entry{
		{Title: "Spotify", Detail: view.Details("Music")},
		{Title: "Firefox", Detail: view.Details("Browses the web")},
		{Title: "Files", Detail: view.Details("Shows folders")},
	}
	titles := func(query string) []string {
		return rowTitles(rows, sought(rows, query))
	}
	for _, c := range []struct {
		query string
		want  []string
	}{
		{"psotify", []string{"Spotify"}},
		{"frefox", []string{"Firefox"}},
		{"web", []string{"Firefox"}},
	} {
		if got := titles(c.query); !slices.Equal(got, c.want) {
			t.Errorf("%s finds %v, want %v", c.query, got, c.want)
		}
	}
	// Of what is told of a row, such a slip is no part.
	if got := titles("msuic"); len(got) != 0 {
		t.Errorf("msuic finds %v", got)
	}
	if got := titles("flies on"); len(got) != 0 {
		t.Errorf("flies on finds %v", got)
	}
}
