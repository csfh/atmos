package words

import (
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"
)

// names are written with a capital wherever they stand.
var names = []string{"Atmos", "Bluetooth", "Caps", "Docker", "Git", "Hyprland", "Linux", "Num", "Omarchy"}

// Several is the label of a choice as the name of what there is to choose from: "Time zone" is one of "time zones".
func Several(label string) string {
	name := Within(label)
	if strings.HasSuffix(name, "s") {
		return name
	}
	return name + "s"
}

// Within is a label within a sentence: "Copy kernel version", but "Copy IP address" and "Copy Omarchy version".
func Within(label string) string {
	if strings.HasPrefix(label, "Do Not Disturb") || strings.HasPrefix(label, "Secure Boot") {
		return label
	}
	first, _, _ := strings.Cut(label, " ")
	letter, size := utf8.DecodeRuneInString(label)
	if size == 0 || slices.Contains(names, first) || strings.ContainsFunc(first[size:], unicode.IsUpper) {
		return label
	}
	return string(unicode.ToLower(letter)) + label[size:]
}
