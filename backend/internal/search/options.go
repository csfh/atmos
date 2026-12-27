package search

import (
	"slices"
	"sort"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// inside is how little an option fits that has what was typed in the middle of a word.
const inside = 4

// Menu are the options that a choice setting can be set to, as they are now: those that it finds on this machine, and
// those that are always the same.
func Menu(m machine.Machine, name string) []metric.Option {
	options := slices.Clone(m.Reading(name).Options)
	if of, ok := metric.Named(name); ok {
		for _, option := range of.Options {
			options = append(options, metric.Option{Value: option, Label: words.Option(of.Name, option)})
		}
	}
	return options
}

// InMenu is what a search of a menu finds.
func InMenu(all []metric.Option, query string) view.Options {
	found := Options(all, query)
	out := view.Options{Options: found, Says: strconv.Itoa(len(found)) + " options"}
	switch len(found) {
	case 0:
		out.Options, out.Says = []metric.Option{}, noMatch(query)
	case 1:
		out.Says = "1 option"
	}
	for _, option := range found {
		if name, ok := KnownAs(option, query); ok {
			if out.Known == nil {
				out.Known = map[string]string{}
			}
			out.Known[option.Value] = name
		}
	}
	return out
}

// Options are the options of a menu that have every word of a query, or else have them but for a typo. Whole words come
// first, then what words begin with, and last what is within them. Of those that fit alike, the ones that are called so
// come before those that have it among their other names, in the order of the menu. A few letters within a word are only
// looked for when nothing fits better, or "us" would find Russian too.
func Options(all []metric.Option, query string) []metric.Option {
	query = unaccented(query)
	if strings.TrimSpace(query) == "" {
		return all
	}
	labels := make([]string, len(all))
	alsos := make([]string, len(all))
	for i, option := range all {
		labels[i] = unaccented(option.Label)
		alsos[i] = unaccented(strings.Join(option.Also, ", "))
	}
	type scored struct {
		option metric.Option
		rank   int
		// notCalled is whether it is not called just what was typed.
		notCalled bool
		label     string
	}
	var found []scored
	for i, option := range all {
		if rank, ok := optionRank(labels[i], alsos[i], query); ok {
			found = append(found, scored{option, rank, labels[i] != strings.TrimSpace(query), labels[i]})
		}
	}
	sort.SliceStable(found, func(i, j int) bool {
		a, b := found[i], found[j]
		if a.rank != b.rank {
			return a.rank < b.rank
		}
		return !a.notCalled && b.notCalled
	})
	if shortQuery(query) && len(found) > 0 && found[0].rank < inside {
		found = slices.DeleteFunc(found, func(s scored) bool { return s.rank >= inside })
	}
	if len(found) == 0 {
		return nearOptions(all, labels, alsos, query)
	}
	out := make([]metric.Option, 0, len(found))
	for _, s := range found {
		out = append(out, s.option)
	}
	return out
}

// nearOptions are the options that nearly have what was typed, for a query that finds none: first by their names, then by
// their other names, and last by how their names resemble it.
func nearOptions(all []metric.Option, labels, alsos []string, query string) []metric.Option {
	by := func(fits func(label, also string) bool) []metric.Option {
		var out []metric.Option
		for i, option := range all {
			if fits(labels[i], alsos[i]) {
				out = append(out, option)
			}
		}
		return out
	}
	near := by(func(label, _ string) bool { return nearly(label, query) })
	if len(near) == 0 {
		near = by(func(_, also string) bool { return nearly(also, query) })
	}
	if len(near) == 0 {
		return by(func(label, _ string) bool { return resembles(label, query) })
	}
	return near
}

// shortQuery is whether every word of a query is short and only letters, which is too little to find much by.
func shortQuery(query string) bool {
	for word := range strings.FieldsSeq(query) {
		if utf8.RuneCountInString(word) > 3 || !allLetters(word) {
			return false
		}
	}
	return true
}

func allLetters(word string) bool {
	for _, c := range word {
		if !unicode.IsLetter(c) {
			return false
		}
	}
	return true
}

// optionRank is how well an option fits a query, from 0 where the words are whole. As good as the word that fits worst,
// and a word that fits only among the other names counts one less.
func optionRank(label, also, query string) (int, bool) {
	worst := -1
	for asked := range strings.FieldsSeq(query) {
		// A word that is only among the other names fits one less well.
		fit, ok := bestFit(label, asked)
		if other, ok2 := bestFit(also, asked); ok2 && (!ok || other+1 < fit) {
			fit, ok = other+1, true
		}
		if !ok {
			return 0, false
		}
		worst = max(worst, fit)
	}
	return worst, worst >= 0
}

// bestFit is how well a word that was typed fits a text, from 0 where that has it as a whole word.
func bestFit(text, asked string) (int, bool) {
	best, found := 0, false
	for from := 0; ; {
		i := strings.Index(text[from:], asked)
		if i < 0 {
			break
		}
		at := from + i
		end := at + len(asked)
		before, after := wordEdge(text, at, end)
		fit := inside
		switch {
		case before && after:
			fit = 0
		case before:
			fit = 2
		}
		if !found || fit < best {
			best = fit
		}
		found = true
		from = end
	}
	return best, found
}

// wordEdge is whether the match from at to end starts and ends a word: the letter beside it, if any, is not one.
func wordEdge(text string, at, end int) (before, after bool) {
	before, after = true, true
	if at > 0 {
		c, _ := utf8.DecodeLastRuneInString(text[:at])
		before = !isLetterOrNumber(c)
	}
	if end < len(text) {
		c, _ := utf8.DecodeRuneInString(text[end:])
		after = !isLetterOrNumber(c)
	}
	return before, after
}

func isLetterOrNumber(c rune) bool { return unicode.IsLetter(c) || unicode.IsNumber(c) }

// KnownAs is the other name of an option that has what was typed, where the one it goes by doesn't: "Mumbai" of Kolkata.
func KnownAs(option metric.Option, query string) (string, bool) {
	label, query := unaccented(option.Label), unaccented(query)
	var asked []string
	for word := range strings.FieldsSeq(query) {
		if fit, ok := bestFit(label, word); !ok || fit >= inside {
			asked = append(asked, word)
		}
	}
	if len(asked) == 0 {
		return "", false
	}
	whole := strings.Join(asked, " ")
	own := allWords(asked, func(a string) bool { return strings.Contains(label, a) })
	if best, ok := bestAlso(option.Also, asked, whole, own); ok {
		return best, true
	}
	if own || nearly(label, query) {
		return "", false
	}
	for _, name := range option.Also {
		if nearly(unaccented(name), whole) {
			return name, true
		}
	}
	return "", false
}

// bestAlso is the other name that fits the words that were typed best, and of those, the one that is called just them.
// Where the option is called what was typed, only a name that fits less well than that is one.
func bestAlso(names, asked []string, whole string, own bool) (string, bool) {
	best, bestKey, found := "", 0, false
	for _, name := range names {
		fit, ok := worstFit(unaccented(name), asked)
		if !ok || own && fit >= inside {
			continue
		}
		key := fit * 2
		if unaccented(name) != whole {
			key++
		}
		if !found || key < bestKey {
			best, bestKey, found = name, key, true
		}
	}
	return best, found
}

// worstFit is how well all of the words fit a text, as the one that fits worst.
func worstFit(text string, asked []string) (int, bool) {
	worst := 0
	for _, word := range asked {
		fit, ok := bestFit(text, word)
		if !ok {
			return 0, false
		}
		worst = max(worst, fit)
	}
	return worst, true
}
