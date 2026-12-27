package metrics

import (
	"errors"
	"strings"
)

// either is the word for on, or the one for off.
func either(on bool, yes, no string) string {
	if on {
		return yes
	}
	return no
}

// titled turns tokyo-night into Tokyo Night, as Omarchy's menus do.
func titled(slug string) string {
	words := strings.FieldsFunc(slug, func(r rune) bool { return r == '-' || r == '_' || r == ' ' })
	for i, w := range words {
		words[i] = strings.ToUpper(w[:1]) + w[1:]
	}
	return strings.Join(words, " ")
}

func cutLast(s, sep string) (before, after string, found bool) {
	if i := strings.LastIndex(s, sep); i >= 0 {
		return s[:i], s[i+len(sep):], true
	}
	return s, "", false
}

func onOff(on bool) string { return either(on, "on", "off") }

var errOneLine = errors.New("enter a single line of text")

func oneLine(s string) error {
	if strings.TrimSpace(s) == "" || strings.ContainsAny(s, "\n\r\x00") {
		return errOneLine
	}
	return nil
}

// nameLimit is how many characters the name of a person or a place can have, which leaves room for any.
const nameLimit = 100
