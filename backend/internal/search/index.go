package search

import (
	"strings"
	"sync"
	"unicode"

	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// place is a page, or a setting or a row on it, and what it can be found by.
type place struct {
	found found
	// label is the name of it, and also what else it is called by.
	label []string
	also  []string
	// about is what stands around it: its hint, its section and its buttons.
	about []string
	// closely is the same without a section that is called by several things, such as "Lock, suspend, and shut down".
	// Each of its settings is only one of them.
	closely []string
	// page is the name of its page. It narrows a search, but finds nothing alone.
	page []string
}

var allPlaces = sync.OnceValue(buildPlaces)

// tokens are the words of a text as they are compared, and each two in a row as one: "Wi-Fi" is "wifi" too. Not what an
// address begins with, or "com.mitchellh.ghostty" would be found by "commit", nor a "system drive" by "systemd", the
// "time remaining" by "timer" and what is "past earlier" ones by "paste".
func tokens(text string) []string {
	words := plain(text)
	var pairs []string
	for i := 0; i+1 < len(words); i++ {
		if !chancePair(words[i], words[i+1]) {
			pairs = append(pairs, words[i]+words[i+1])
		}
	}
	return append(words, pairs...)
}

// chancePair is whether two words in a row are only the start of a word of another kind.
func chancePair(first, second string) bool {
	switch first {
	case "com", "org":
		return true
	case "system":
		return strings.HasPrefix(second, "d")
	case "time":
		return strings.HasPrefix(second, "r")
	case "past":
		return strings.HasPrefix(second, "e")
	}
	return false
}

// plain is the words of a text in lower case, without the signs between them.
func plain(text string) []string {
	return strings.FieldsFunc(strings.ToLower(text), func(c rune) bool {
		return !unicode.IsLetter(c) && !unicode.IsNumber(c)
	})
}

// usedFor are how a hint begins when it tells what a setting is used for, which is the same for many. Who looks for the
// password doesn't look for all that ask for it, nor who looks for default apps for what the kernel's defaults are.
var usedFor = []string{"Asks for", "Asks you", "Opens in a terminal", "You will need", "Linux\u00a0default", "Arch\u00a0Linux"}

// whatItIs is a hint without the sentences of what it tells of being used.
func whatItIs(hint string) string {
	var told strings.Builder
	for _, sentence := range strings.SplitAfter(hint, ". ") {
		if !startsWithAny(sentence, usedFor) {
			told.WriteString(sentence)
		}
	}
	return told.String()
}

func startsWithAny(text string, prefixes []string) bool {
	for _, prefix := range prefixes {
		if strings.HasPrefix(text, prefix) {
			return true
		}
	}
	return false
}

// searched is the description of a page without what would find it for something else. What is shown "over time" has
// nothing to do with the time, and some of what is listed is a setting by itself, which comes before its page.
func searched(page pages.Page) string {
	switch page.Slug {
	case "appearance":
		return strings.ReplaceAll(page.About, "app icons, ", "")
	case "defaults":
		return strings.ReplaceAll(page.About, "browser, terminal, editor, and coding agent", "apps")
	}
	return strings.ReplaceAll(page.About, "over time", "")
}

// buildPlaces is every page and every setting, row and list of the pages, each once.
func buildPlaces() []place {
	told := map[[2]string]bool{}
	var out []place
	for _, page := range pages.All {
		out = append(out, place{
			found: found{page: page.Slug, label: page.Label},
			label: tokens(page.Label),
			also:  alsoOf(page.Slug),
			about: append(tokens(string(page.Group)), tokens(searched(page))...),
		})
		for _, section := range page.Sections {
			out = append(out, sectionPlaces(page, section, told)...)
		}
	}
	return out
}

// sectionPlaces are the places of the items of one section of a page.
func sectionPlaces(page pages.Page, section pages.Section, told map[[2]string]bool) []place {
	var out []place
	titled := tokens(section.Title)
	var closely []string
	if !strings.Contains(section.Title, " and ") {
		closely = titled
	}
	for _, item := range section.Items {
		label, hint, ok := itemName(section, item)
		// A list under a setting of the same name is in the same place.
		if !ok || told[[2]string{page.Slug, label}] {
			continue
		}
		told[[2]string{page.Slug, label}] = true
		own := tokens(whatItIs(hint))
		for _, button := range item.ButtonLabels() {
			own = append(own, tokens(button)...)
		}
		key := placeKey(item)
		out = append(out, place{
			label:   tokens(label),
			also:    alsoOf(key),
			about:   concat(titled, own),
			closely: concat(closely, own),
			page:    tokens(page.Label),
			found:   found{page: page.Slug, key: key, hasKey: true, label: label, section: section.Title},
		})
		out = append(out, rowPlaces(page, section, item, key, titled, closely)...)
	}
	return out
}

// itemName is what an item is found by, and its hint, if it is one that can be found at all.
func itemName(section pages.Section, item pages.Item) (label, hint string, ok bool) {
	switch item.Kind() {
	case view.Setting, view.Reading, view.Press:
		return item.Label(), item.Hint(), true
	case view.List:
		return section.Title, "", section.Title != ""
	case view.Chart:
		return item.Label(), "chart history", true
	case view.Drawing:
		_, chosen, _, ok := item.Chooses()
		return chosen, "", ok
	}
	return "", "", false
}

// placeKey is the key that a search leads to: for what is drawn, the place of its choice, and otherwise the key of the item.
func placeKey(item pages.Item) string {
	if _, _, place, ok := item.Chooses(); ok {
		return place
	}
	return item.Key()
}

// rowPlaces are the settings that each row of a list has, in a row of their own, which a search leads to first.
func rowPlaces(page pages.Page, section pages.Section, item pages.Item, key string, titled, closely []string) []place {
	if item.Kind() != view.List {
		return nil
	}
	var out []place
	for _, row := range inRows(item.Metrics()) {
		rowKey := key + " " + row
		out = append(out, place{
			label:   tokens(row),
			also:    alsoOf(rowKey),
			about:   titled,
			closely: closely,
			page:    tokens(page.Label),
			found:   found{page: page.Slug, key: rowKey, hasKey: true, label: row, section: section.Title},
		})
	}
	return out
}

// alsoOf is what else a key is called by, as words.
func alsoOf(key string) []string {
	for _, entry := range also {
		if entry.key == key {
			return tokens(entry.also)
		}
	}
	return nil
}

func concat(parts ...[]string) []string {
	var out []string
	for _, part := range parts {
		out = append(out, part...)
	}
	return out
}
