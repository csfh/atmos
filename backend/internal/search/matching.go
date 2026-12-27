package search

import (
	"slices"
	"strings"
	"unicode/utf8"
)

// means is whether a word of a query means a word of a place: as it is, as a part of it, or but for a typo.
type means func(asked, word string) bool

// within is whether a word has another in it. Of four letters or less that is chance: there is a "lid" in "solid",
// and a "ping" in "typing".
func within(asked, word string) bool {
	return utf8.RuneCountInString(asked) > 4 && strings.Contains(word, asked)
}

// unaccented is a text in lower case and without accents, as names are typed on a keyboard that has none.
func unaccented(text string) string {
	var out strings.Builder
	for _, c := range strings.ToLower(text) {
		if c == '\u0307' {
			continue
		}
		out.WriteRune(plainLetter(c))
	}
	return out.String()
}

// accentFolds are the letters that have an accent, each with the plain letter that it is typed as.
var accentFolds = func() map[rune]rune {
	folds := map[rune]rune{'’': '\'', '−': '-'}
	for plain, accented := range map[rune]string{
		'a': "àáâãäåāăą", 'c': "çćč", 'd': "ďđ", 'e': "èéêëēęě", 'g': "ğ", 'i': "ìíîïīı", 'l': "ł", 'n': "ñńň",
		'o': "òóôõöøōő", 'r': "ř", 's': "śšşș", 't': "ťț", 'u': "ùúûüūůű", 'y': "ýÿ", 'z': "źżž",
	} {
		for _, c := range accented {
			folds[c] = plain
		}
	}
	return folds
}()

// plainLetter is the letter without its accent, or the letter itself.
func plainLetter(c rune) rune {
	if plain, ok := accentFolds[c]; ok {
		return plain
	}
	return c
}

// nearly is whether a text has every word of a lower-case query, but for a typo in some.
func nearly(text, query string) bool {
	parts := plain(query)
	if len(parts) == 0 {
		return false
	}
	for _, asked := range parts {
		if !strings.Contains(text, asked) && !slips(asked, text) {
			return false
		}
	}
	return true
}

// slips is whether one of the words of a text is mistyped as asked.
func slips(asked, text string) bool {
	return slices.ContainsFunc(plain(text), func(word string) bool { return mistyped(asked, word) })
}

// isAllOf is whether a name is a whole name, though its words may still be typed. Two letters are of too many.
func isAllOf(name, query []string) bool {
	long := slices.ContainsFunc(query, func(asked string) bool { return utf8.RuneCountInString(asked) > 2 })
	if !long || len(name) != len(query) {
		return false
	}
	for i, asked := range query {
		if !strings.HasPrefix(name[i], asked) {
			return false
		}
	}
	return true
}

// resembles is whether a name has every word of a query but for a slip near the start of some, which nearly doesn't
// forgive.
func resembles(name, query string) bool {
	return closeTo(plain(name), plain(query))
}

// closeTo is resembles of words that are already split.
func closeTo(name, asked []string) bool {
	if len(asked) == 0 {
		return false
	}
	near := func(asked, word string) bool { return utf8.RuneCountInString(asked) >= 5 && slipped(asked, word) }
	has := func(asked string) bool {
		return slices.ContainsFunc(name, func(word string) bool {
			return strings.HasPrefix(word, asked) || near(asked, word)
		})
	}
	for _, word := range asked {
		if !has(word) {
			return false
		}
	}
	return true
}

// slipped is whether asked is the start of word, or all of it if it is short, but for one slip anywhere: a letter left
// out, two swapped, or in longer words one too many or a wrong one. A wrong one says the least, or "printer" would be a
// pointer.
func slipped(asked, word string) bool {
	a, w := []rune(asked), []rune(word)
	long := len(a)
	at := commonPrefix(a, w)
	if long < 4 || at == long || at == len(w) || at == 0 && long < 6 {
		return false
	}
	rest, left := a[at:], w[at:]
	return slipFits(rest, left[1:], long) ||
		swapFits(rest, left, long) ||
		long >= 6 && slipFits(rest[1:], left, long) ||
		long >= 8 && slipFits(rest[1:], left[1:], long)
}

// slipFits is whether the rest of the query is the start of the rest of the word, and for a short query, the same.
func slipFits(rest, left []rune, long int) bool {
	if long < 5 {
		return slices.Equal(left, rest)
	}
	return hasRunes(left, rest)
}

// swapFits is whether the first two letters of the rest of the query are swapped in the word, and the rest is the start.
func swapFits(rest, left []rune, long int) bool {
	return len(rest) >= 2 && len(left) >= 2 && rest[0] == left[1] && rest[1] == left[0] && slipFits(rest[2:], left[2:], long)
}

// mistyped is whether asked is the start of word but for one letter that is wrong, missing or too many, or two that are
// swapped. The first two letters are right, or "printer" would be a pointer.
func mistyped(asked, word string) bool {
	if utf8.RuneCountInString(asked) < 5 {
		return false
	}
	a, w := []rune(asked), []rune(word)
	if len(w) < 2 || a[0] != w[0] || a[1] != w[1] {
		return false
	}
	at := commonPrefix(a, w)
	rest, left := a[at:], w[at:]
	switch {
	case len(rest) == 0:
		return true
	case len(left) == 0:
		return len(rest) == 1
	}
	// Each of these is the rest of the query at the start of the rest of the word, but for a letter.
	return hasRunes(left[1:], rest[1:]) ||
		hasRunes(left[1:], rest) ||
		hasRunes(left, rest[1:]) ||
		len(rest) >= 2 && len(left) >= 2 && rest[0] == left[1] && rest[1] == left[0] && hasRunes(left[2:], rest[2:])
}

// commonPrefix is how many letters at the start are the same.
func commonPrefix(a, b []rune) int {
	n := 0
	for n < len(a) && n < len(b) && a[n] == b[n] {
		n++
	}
	return n
}

// hasRunes is whether text begins with prefix.
func hasRunes(text, prefix []rune) bool {
	return len(prefix) <= len(text) && slices.Equal(text[:len(prefix)], prefix)
}

// startsWith is whether the word begins with the asked one.
func startsWith(asked, word string) bool { return strings.HasPrefix(word, asked) }

// allWords is whether the test says yes of every word, which is so of none at all.
func allWords(words []string, test func(string) bool) bool {
	for _, word := range words {
		if !test(word) {
			return false
		}
	}
	return true
}

// anyWord is whether the test says yes of one word at least.
func anyWord(words []string, test func(string) bool) bool {
	return slices.ContainsFunc(words, test)
}
