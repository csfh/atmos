package search

import (
	"slices"
	"strings"
)

// subject is a query without what everything here is: "theme settings" are those of the theme.
func subject(query string) string {
	kinds := []string{"settings", "setting", "options", "preferences", "configuration"}
	rest, last, ok := cutLastWord(strings.TrimRight(query, " \t\n"))
	if ok && strings.TrimSpace(rest) != "" && slices.Contains(kinds, strings.ToLower(last)) {
		return rest
	}
	return query
}

// cutLastWord is a text without its last word, and that word, if there is a space before it.
func cutLastWord(text string) (rest, last string, ok bool) {
	i := strings.LastIndexByte(text, ' ')
	if i < 0 {
		return "", "", false
	}
	return text[:i], text[i+1:], true
}

// whole is the words of a query as one each, where "Wi-fi" is one word, or it would find whatever has a "wi" and a "fi".
// "Sound/volume" is two.
func whole(query string) []string {
	var out []string
	for word := range strings.FieldsSeq(query) {
		if joined := strings.Join(plain(word), ""); joined != "" {
			out = append(out, joined)
		}
	}
	return out
}

// withoutAsides is a query without the words that say that somebody wants to change something, or all of it if it is
// only those.
func withoutAsides(query string) string {
	var about []string
	for word := range strings.FieldsSeq(query) {
		if !isAside(strings.ToLower(word)) {
			about = append(about, word)
		}
	}
	if len(about) == 0 {
		return query
	}
	return strings.Join(about, " ")
}

// isAside is whether a word is one that only asks, or says that something is to be done.
func isAside(word string) bool {
	return slices.Contains(asking, word) || slices.Contains(aside, word)
}

// asking is what makes a question of what is looked for.
var asking = []string{
	"a", "am", "an", "are", "can", "computer", "did", "do", "does", "gets", "getting", "have", "how", "i", "is", "it",
	"laptop", "many", "much", "my", "pc", "so", "the", "to", "what", "where", "which", "who", "why",
}

// aside is what says that somebody wants to do something, not what it is about.
var aside = []string{
	"add", "adjust", "and", "change", "check", "choose", "config", "configuration", "configure", "disable", "edit",
	"enable", "for", "from", "get", "make", "manager", "not", "off", "now", "open", "options", "preferences", "select",
	"set", "setting", "settings", "too", "turn", "use", "with", "working",
}

// joined are the words of a query with two short ones together as one, where that begins a word of a place: "Wi fi" is
// "wifi" too. Longer parts say enough by themselves, but these begin a lot of words.
func joined(words []string) []string {
	short := func(word string) bool { return len([]rune(word)) <= 3 }
	var out []string
	open := false
	for _, word := range words {
		n := len(out)
		if n > 0 && open && short(out[n-1]) && short(word) && knownPrefix(out[n-1]+word) {
			out[n-1] += word
			open = false
			continue
		}
		out = append(out, word)
		open = true
	}
	return out
}

// knownPrefix is whether a word begins the name or another name of some place.
func knownPrefix(start string) bool {
	for _, p := range allPlaces() {
		for _, word := range append(append([]string{}, p.label...), p.also...) {
			if strings.HasPrefix(word, start) {
				return true
			}
		}
	}
	return false
}

// telling is the words of a query that can say why something was found. In "how do I change my wallpaper" the first
// three only ask, and "do" is in "dock" too. With nothing else, they are what is looked for.
func telling(query string) string {
	var words []string
	for word := range strings.FieldsSeq(query) {
		word = strings.TrimRight(word, "?")
		if word != "" && !slices.Contains(asking, strings.ToLower(word)) {
			words = append(words, word)
		}
	}
	if len(words) == 0 {
		return query
	}
	return strings.Join(words, " ")
}
