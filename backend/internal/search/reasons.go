package search

import (
	"slices"
	"sort"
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
		if len(marks(pageLabel(page), word, 3)) == 0 {
			unsaid = append(unsaid, word)
		}
	}
	if len(unsaid) == 0 {
		return nil
	}
	whole := pageAbout(page)
	listed := strings.Split(strings.TrimSuffix(whole, "."), ", ")
	has := func(part string) bool {
		return slices.ContainsFunc(unsaid, func(word string) bool { return len(marks(part, word, 5)) > 0 })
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
	has := func(text, word string) bool { return len(marks(text, word, 5)) > 0 }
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
		if len(marks(part, word, 5)) > 0 {
			return &view.Why{Sentence: sentence, Asked: word}
		}
	}
	return nil
}

// marks are where the words of a query are in a name, as byte ranges from first to last: where a word starts with one,
// or else in the middle of a word, if they have `least` letters. "wifi" is in "Wi-Fi" too.
func marks(name, query string, least int) [][2]int {
	// Of the same length, which ToLower may not be.
	name = asciiLower(name)
	find := func(asked string) ([2]int, bool) {
		var all []int
		for at := 0; ; {
			i := strings.Index(name[at:], asked)
			if i < 0 {
				break
			}
			all = append(all, at+i)
			at += i + len(asked)
		}
		startsWord := func(at int) bool {
			before, _ := utf8.DecodeLastRuneInString(name[:at])
			return at == 0 || !(unicode.IsLetter(before) || unicode.IsNumber(before))
		}
		for _, at := range all {
			if startsWord(at) {
				return [2]int{at, at + len(asked)}, true
			}
		}
		if len(all) > 0 && len(asked) >= least {
			return [2]int{all[0], all[0] + len(asked)}, true
		}
		return runTogether(name, asked)
	}
	var found [][2]int
	for asked := range strings.FieldsSeq(strings.ToLower(query)) {
		if mark, ok := find(asked); ok {
			found = append(found, mark)
		}
	}
	sort.Slice(found, func(i, j int) bool {
		if found[i][0] != found[j][0] {
			return found[i][0] < found[j][0]
		}
		return found[i][1] < found[j][1]
	})
	return mergeMarks(found)
}

// mergeMarks joins the marks that meet or overlap.
func mergeMarks(sorted [][2]int) [][2]int {
	var out [][2]int
	for _, mark := range sorted {
		if n := len(out); n > 0 && mark[0] <= out[n-1][1] {
			out[n-1][1] = max(out[n-1][1], mark[1])
			continue
		}
		out = append(out, mark)
	}
	return out
}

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

// runTogether is where a name has asked from the start of a word on, but for the spaces and signs in between.
func runTogether(name, asked string) ([2]int, bool) {
	// Less than this is no word that goes on in the next.
	if utf8.RuneCountInString(asked) < 3 {
		return [2]int{}, false
	}
	isLetter := func(c rune) bool { return unicode.IsLetter(c) || unicode.IsNumber(c) }
	for from, c := range name {
		if !isLetter(c) || from > 0 && lastRuneIsLetter(name[:from], isLetter) {
			continue
		}
		end, ok := matchRun(name[from:], asked, isLetter)
		if ok {
			return [2]int{from, from + end}, true
		}
	}
	return [2]int{}, false
}

// matchRun is where the letters of a name, skipping what is not a letter, spell asked, and where that ends.
func matchRun(name, asked string, isLetter func(rune) bool) (int, bool) {
	end, at := 0, 0
	for _, want := range asked {
		c, next, ok := nextLetter(name, at, isLetter)
		if !ok || c != want {
			return 0, false
		}
		at, end = next, next
	}
	return end, true
}

// nextLetter is the first letter of a name from this place on, and where it ends.
func nextLetter(name string, at int, isLetter func(rune) bool) (rune, int, bool) {
	for at < len(name) {
		c, size := utf8.DecodeRuneInString(name[at:])
		at += size
		if isLetter(c) {
			return c, at, true
		}
	}
	return 0, at, false
}

// lastRuneIsLetter is whether a text ends with a letter.
func lastRuneIsLetter(text string, isLetter func(rune) bool) bool {
	c, _ := utf8.DecodeLastRuneInString(text)
	return isLetter(c)
}
