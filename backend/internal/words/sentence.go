package words

import (
	"strings"
	"unicode"
	"unicode/utf8"
)

// unit is the systemd unit of atmosd, a name that a sentence can begin with as it is.
const unit = "atmosd"

// Sentence is what went wrong as a sentence of its own. Reasons are written to follow a colon.
func Sentence(reason string) string {
	said := Capital(strings.TrimRightFunc(reason, unicode.IsSpace))
	if last, _ := utf8.DecodeLastRuneInString(said); said == "" || strings.ContainsRune(".!?…:", last) {
		return said
	}
	return said + "."
}

// Capital begins a sentence, but for the name of a program or a file.
func Capital(words string) string {
	first, _, _ := strings.Cut(words, " ")
	other := func(c rune) bool { return !unicode.IsLetter(c) && c != '\'' }
	if first == unit || strings.ContainsFunc(first, other) {
		return words
	}
	return Raised(words)
}

// Raised has its first letter as a capital, whatever it is of.
func Raised(words string) string {
	first, size := utf8.DecodeRuneInString(words)
	if size == 0 {
		return ""
	}
	return string(unicode.ToUpper(first)) + words[size:]
}

// Titled is a value as a name: "power-saver" as "Power saver".
func Titled(slug string) string {
	return Raised(strings.NewReplacer("-", " ", "_", " ").Replace(slug))
}
