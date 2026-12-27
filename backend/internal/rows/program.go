package rows

import (
	"slices"
	"strings"
)

// knownAs is what a program is called: as the app that it is, and then also by its own name, if that says something
// else. Chrome says nothing that "Google Chrome" doesn't, and agy does of "Antigravity". That a file is a Windows
// program is nothing else.
func knownAs(app, program string) (string, string) {
	if app == "" {
		return program, ""
	}
	bare := strings.TrimSuffix(program, ".exe")
	of := wordsOf(app)
	for _, word := range wordsOf(bare) {
		if !slices.ContainsFunc(of, func(said string) bool { return strings.EqualFold(said, word) }) {
			return app, program
		}
	}
	return app, ""
}

// wordsOf are the words of a name, which are what is between anything else.
func wordsOf(name string) []string {
	return strings.FieldsFunc(name, func(c rune) bool { return !isWord(c) })
}
