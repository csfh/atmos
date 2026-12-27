package search

import (
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// toldBy is why a page is found when its name doesn't say so: what its description lists that has a word of the query
// which isn't in the name, or else all of the description, as for "earbuds". The whole description is sent, and the
// part of it that has the word, which is the half of a part joined by "and" that has it. The window cuts them to fit
// its width: a page is only told of by the part where the whole of it is too long.
func toldBy(page, query string) *view.Why {
	query = telling(query)
	var unsaid []string
	for word := range strings.FieldsSeq(query) {
		if !says(pageLabel(page), word, 3) {
			unsaid = append(unsaid, word)
		}
	}
	if len(unsaid) == 0 {
		return nil
	}
	whole := pageAbout(page)
	listed := strings.Split(strings.TrimSuffix(whole, "."), ", ")
	has := func(part string) bool {
		return slices.ContainsFunc(unsaid, func(word string) bool { return says(part, word, 5) })
	}
	why := &view.Why{Sentence: whole}
	for _, part := range listed {
		part = strings.TrimPrefix(part, "and ")
		if has(part) {
			why.Part = words.Raised(halfWith(part, has))
			break
		}
	}
	return why
}

// halfWith is the one of the two halves of a part, joined by " and ", that has the word: "its clock" of "its clock and
// widgets". A part without that is the part.
func halfWith(part string, has func(string) bool) string {
	if !strings.Contains(part, " and ") {
		return part
	}
	for half := range strings.SplitSeq(part, " and ") {
		if has(half) {
			return half
		}
	}
	return part
}

// pageAbout is the description of a page, as it is said of the page.
func pageAbout(slug string) string {
	for _, p := range pages.All {
		if p.Slug == slug {
			return p.About
		}
	}
	return ""
}

// foundIn is why a setting is found when neither its name nor its place says so: the sentence below its name that has a
// word of the query. The whole sentence is sent, with the word, and the window cuts it to fit around that word.
func foundIn(f found, query string) *view.Why {
	if !f.hasKey || f.isThing {
		return nil
	}
	has := func(text, word string) bool { return says(text, word, 5) }
	query = telling(query)
	around := []string{f.name(), f.section, pageLabel(f.page)}
	for word := range strings.FieldsSeq(query) {
		if slices.ContainsFunc(around, func(text string) bool { return has(text, word) }) {
			continue
		}
		hint := whatItIs(hintOf(f.page, f.key))
		for sentence := range strings.SplitSeq(hint, ". ") {
			if !has(sentence, word) {
				continue
			}
			return sentenceWith(sentence, word)
		}
	}
	return nil
}

// sentenceWith is a sentence, trimmed, with the word that it was found by, if the sentence has that word.
func sentenceWith(sentence, word string) *view.Why {
	sentence = strings.TrimSuffix(strings.TrimSpace(sentence), ".")
	for part := range strings.SplitSeq(sentence, " ") {
		if says(part, word, 5) {
			return &view.Why{Sentence: sentence, Asked: word}
		}
	}
	return nil
}

// says is whether a text says a word: it has one that starts so, or else has it in the middle of one, if it has `least`
// letters. "wifi" is in "Wi-Fi" too.
func says(text, word string, least int) bool {
	// Of the same length, which ToLower may not be.
	text, word = asciiLower(text), strings.ToLower(word)
	for at := 0; ; {
		i := strings.Index(text[at:], word)
		if i < 0 {
			return runTogether(text, word)
		}
		at += i
		if len(word) >= least || !endsInLetter(text[:at]) {
			return true
		}
		at += len(word)
	}
}

func isLetter(c rune) bool { return unicode.IsLetter(c) || unicode.IsNumber(c) }

// asciiLower is a text with its capital letters made small, and nothing else changed.
func asciiLower(text string) string {
	b := []byte(text)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 'a' - 'A'
		}
	}
	return string(b)
}

// runTogether is whether a text has asked from the start of a word on, but for the spaces and signs in between.
func runTogether(text, asked string) bool {
	// Less than this is no word that goes on in the next.
	if utf8.RuneCountInString(asked) < 3 {
		return false
	}
	for from, c := range text {
		if isLetter(c) && !endsInLetter(text[:from]) && matchRun(text[from:], asked) {
			return true
		}
	}
	return false
}

// matchRun is whether the letters of a text, skipping what is not a letter, spell asked.
func matchRun(text, asked string) bool {
	at := 0
	for _, want := range asked {
		c, next, ok := nextLetter(text, at)
		if !ok || c != want {
			return false
		}
		at = next
	}
	return true
}

// nextLetter is the first letter of a name from this place on, and where it ends.
func nextLetter(name string, at int) (rune, int, bool) {
	for at < len(name) {
		c, size := utf8.DecodeRuneInString(name[at:])
		at += size
		if isLetter(c) {
			return c, at, true
		}
	}
	return 0, at, false
}

// endsInLetter is whether a text does.
func endsInLetter(text string) bool {
	c, _ := utf8.DecodeLastRuneInString(text)
	return isLetter(c)
}
