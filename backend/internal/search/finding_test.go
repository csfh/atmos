package search

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/pages"
)

func TestEveryOtherNameIsOfAPlace(t *testing.T) {
	for _, entry := range also {
		known := false
		for _, p := range allPlaces() {
			// A page is called by its slug.
			name := p.found.page
			if p.found.hasKey {
				name = p.found.key
			}
			if name == entry.key {
				known = true
				break
			}
		}
		if !known {
			t.Errorf("nothing is called %s", entry.key)
		}
	}
}

func TestSearchFindsSettingsAndPages(t *testing.T) {
	has := func(query, page, label string) bool {
		for _, f := range lookFor(query) {
			if f.page == page && f.label == label {
				return true
			}
		}
		return false
	}
	if got, ok := firstOf("blueto"); !ok || got != (at{"bluetooth", "Bluetooth"}) {
		t.Errorf("blueto finds %v first", got)
	}
	if !has("night light", "displays", "Night light") {
		t.Error("night light is not found")
	}
	if !has("inner gaps", "windows", "Inner gaps") {
		t.Error("inner gaps is not found")
	}
	if !has("SWAPP", "tweaks", "Swappiness") {
		t.Error("SWAPP is not found")
	}
	if len(lookFor("zzz")) != 0 {
		t.Error("zzz finds something")
	}
	// By what a button in its row does.
	expectFirst(t, "remove the fingerprint", "security", "Fingerprint")
	expectFirst(t, "stop recording", "capture", "Recording status")
	if got := len(lookFor("  ")); got != len(pages.All) {
		t.Errorf("a blank query finds %d, want all %d pages", got, len(pages.All))
	}
	// Many of a thing are still that thing.
	for _, c := range []struct{ query, label string }{
		{"themes", "Theme"}, {"theme", "Theme"}, {"fonts", "Font"}, {"borders", "Border"},
	} {
		var setting string
		for _, f := range lookFor(c.query) {
			if f.hasKey {
				setting = f.label
				break
			}
		}
		if setting != c.label {
			t.Errorf("%s: setting %q, want %q", c.query, setting, c.label)
		}
	}
}

// "Lock, suspend, and shut down" is where to log out, and logging out is none of them.
func TestASectionOfSeveralThingsTellsLittleOfEach(t *testing.T) {
	if labels := labelsOf("suspend"); slices.Contains(labels, "Log out") {
		t.Errorf("suspend finds log out: %v", labels)
	}
	if labels := labelsOf("layout"); slices.Contains(labels, "Shadows") {
		t.Errorf("layout finds shadows: %v", labels)
	}
	// Nothing is called so.
	if labels := labelsOf("effects"); !slices.Contains(labels, "Shadows") {
		t.Errorf("effects does not find shadows: %v", labels)
	}
	// This section is about one thing.
	if labels := labelsOf("keyboard"); !slices.Contains(labels, "Repeat rate") {
		t.Errorf("keyboard does not find repeat rate: %v", labels)
	}
}

// The search has no memory of what it found before, so what it finds is the same each time it is asked.
func TestWhatIsFoundIsTheSameEachTime(t *testing.T) {
	for _, query := range []string{"wifi", "wifi", "wifi settings", "zzz", "wifi", "blutooth", "blutooth", ""} {
		if first, again := lookFor(query), lookFor(query); !slices.Equal(first, again) {
			t.Errorf("%s: %v, then %v", query, first, again)
		}
		if !slices.Equal(fitting(query), fit(query)) {
			t.Errorf("%s: fitting and fit differ", query)
		}
	}
}

func TestNothingIsFoundTwice(t *testing.T) {
	seen := map[[2]string]bool{}
	for _, p := range allPlaces() {
		if !p.found.hasKey {
			continue
		}
		pair := [2]string{p.found.page, p.found.label}
		if seen[pair] {
			t.Errorf("%s %s is a place twice", pair[0], pair[1])
		}
		seen[pair] = true
	}
	count := func(query, label string) int {
		n := 0
		for _, f := range lookFor(query) {
			if f.label == label {
				n++
			}
		}
		return n
	}
	if n := count("wifi", "Wi-Fi"); n != 1 {
		t.Errorf("wifi finds Wi-Fi %d times", n)
	}
	if n := count("displays", "Displays"); n != 1 {
		t.Errorf("displays finds Displays %d times", n)
	}
	// A switch by the name of its page is something else.
	if n := count("bluetooth", "Bluetooth"); n != 2 {
		t.Errorf("bluetooth finds Bluetooth %d times", n)
	}
}

// Words that people use for what has another name here.
func TestAWordTooManyIsNoDeadEnd(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"change wallpaper", "appearance", "Wallpaper"},
		{"own photo", "appearance", "Add a wallpaper"},
		{"make text bigger", "appearance", "Text size"},
		{"set my username", "accounts", "Username"},
		{"wifi password", "network", "Connect to another network"},
		{"battery percentage", "power", "Battery level"},
		{"volume knob", "sound", "Volume"},
		{"shutdown", "power", "Shut down"},
		{"sign out", "power", "Log out"},
		{"reboot", "power", "Restart"},
		{"hide the bar", "bar", "Show the bar"},
		{"lock after 5 minutes", "idle", "Lock the screen after"},
		{"start an app on boot", "applications", "Startup apps"},
	} {
		found := lookFor(c.query)
		ok := false
		for _, f := range found[:min(3, len(found))] {
			ok = ok || f.page == c.page && f.label == c.label
		}
		if !ok {
			t.Errorf("%s: %v", c.query, firstFew(found))
		}
	}
	// All of the words still say more than some of them.
	for _, f := range lookFor("night light") {
		if f.page != "displays" {
			t.Errorf("night light finds %s %s", f.page, f.label)
		}
	}
	// Nothing is made of nothing.
	for _, query := range []string{"zzz", "zzz qqq", "how to zzz"} {
		expectNone(t, query)
	}
}

// What is called just what is asked for comes before a page that only tells of it, or that it is on. A page that is
// called so too stays first, as does one that is meant by the word where the setting is on another.
func TestASettingOfThatNameComesBeforeThePage(t *testing.T) {
	for _, c := range []struct{ query, page, label string }{
		{"wallpaper", "appearance", "Wallpaper"},
		{"wallp", "appearance", "Wallpaper"},
		{"vpn", "network", "VPN"},
		{"volume", "sound", "Volume"},
		{"bluetooth", "bluetooth", "Bluetooth"},
		// The bar has one, but this is mostly the wallpaper.
		{"background", "appearance", "Appearance"},
		// None is called just that.
		{"mouse", "input", "Input"},
		{"uninstall", "applications", "Applications"},
	} {
		expectFirst(t, c.query, c.page, c.label)
	}
	// The page is still there.
	if !slices.Contains(lookFor("wallpaper"), pageFound("appearance", "Appearance")) {
		t.Error("the appearance page is not found for wallpaper")
	}
}

// firstFew are the labels of the first few found, for a message.
func firstFew(found []found) []string {
	var out []string
	for _, f := range found[:min(5, len(found))] {
		out = append(out, f.label)
	}
	return out
}
