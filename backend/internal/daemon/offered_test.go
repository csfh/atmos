package daemon

import (
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"
)

// What Atmos shows or sets of the system goes through atmosd. What a window needs only to be a good window, such as its
// fonts and how it looked last, it sees to by itself. So atmosd offers none of that: whatever is added has to be added
// here as well, with what it is.
var (
	offered = map[string]string{
		"version":         "Atmos: which atmosd this is",
		"daemon.stop":     "Atmos: ends it",
		"daemon.restart":  "Atmos: starts it anew",
		"metrics.list":    "settings and system: all there are",
		"metrics.get":     "settings and system: what they are",
		"metrics.watch":   "settings and system: what they are from now on",
		"metrics.refresh": "settings and system: has them read again",
		"metrics.history": "system: what readings were",
		"metrics.set":     "settings: changes one",
		"actions.run":     "system: does something",
		"changes.undo":    "settings and system: undoes a change",
		"changes.redo":    "settings and system: makes it again",
		"changes.keep":    "settings and system: keeps one that is on trial",
		"pages.list":      "settings and system: which pages there are",
		"pages.get":       "settings and system: what is on a page",
		"pages.open":      "settings and system: the same, from now on",
		"pages.near":      "settings and system: has pages read ahead",
		"pages.close":     "settings and system: ends pages.open",
		"pages.search":    "system: what a list has of what is typed",
		"frame.open":      "settings of Atmos and system: see TestNothingAroundThePagesIsOnlyForDrawingTheWindow",
		"search":          "settings and system: finds them",
		"search.open":     "settings and system: the same, as it is typed",
		"search.close":    "settings and system: ends search.open",
		"search.options":  "settings: finds a value to choose",
		"pictures.get":    "system: the icons of apps, and wallpapers",
		"displays.move":   "settings: where a display can be moved to",
		"dialog.check":    "settings: whether a value can be set",
		"slider.read":     "settings: which value was typed",
		"typed":           "settings and system: a command of the terminal",
		"files.choose":    "allowed: chooses the file for a setting",
		"window.open":     "allowed: brings the open window to the front",
		"window.came":     "allowed: says that it came",
	}
	events = map[string]string{
		"hello":      "Atmos: which atmosd this is",
		"alive":      "Atmos: it is still there",
		"restarting": "Atmos: it becomes another",
		"metric":     "settings and system, for metrics.watch",
		"page":       "settings and system, for pages.open",
		"charts":     "system, for pages.open",
		"sought":     "system, for pages.search",
		"frame":      "settings of Atmos and system, for frame.open",
		"found":      "settings and system, for search.open",
		"called":     "allowed: brings the open window to the front",
	}
)

func TestNothingIsOfferedThatOnlyAWindowNeeds(t *testing.T) {
	compare := func(what string, there []string, known map[string]string) {
		for _, name := range there {
			if known[name] == "" {
				t.Errorf("%s %s: if only the window needs that, it is to see to it by itself", what, name)
			}
		}
		for name := range known {
			if !slices.Contains(there, name) {
				t.Errorf("%s %s is no longer there", what, name)
			}
		}
	}
	compare("the operation", slices.Collect(maps.Keys(operations)), offered)

	files, _ := filepath.Glob("*.go")
	var sent []string
	for _, file := range files {
		if strings.HasSuffix(file, "_test.go") {
			continue
		}
		text, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		for _, event := range regexp.MustCompile(`(?:Event: +|broadcast\()"(\w+)"`).FindAllStringSubmatch(string(text), -1) {
			sent = append(sent, event[1])
		}
	}
	compare("the event", sent, events)
}
